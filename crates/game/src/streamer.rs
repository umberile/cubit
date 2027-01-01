//! Keeps one style of the city around the camera loaded, generating it on worker threads.

use cubit_render::Renderer;
use cubit_world::measure::cell_at;
use cubit_world::{generate, stream::KEEP, wanted, ChunkGeometry, ChunkId, Style, TIERS};
use glam::{DVec3, IVec3};
use std::collections::HashSet;
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::thread::JoinHandle;

#[derive(Default)]
struct Queue {
    /// Furthest first, so that workers take the nearest from the end.
    jobs: Vec<ChunkId>,
    stop: bool,
}

pub struct Streamer {
    pub style: Style,
    shared: Arc<(Mutex<Queue>, Condvar)>,
    results: mpsc::Receiver<(ChunkId, ChunkGeometry)>,
    workers: Vec<JoinHandle<()>>,
    centre: Option<IVec3>,
    loaded: HashSet<ChunkId>,
    /// Taken by a worker or waiting to be.
    pending: HashSet<ChunkId>,
}

impl Streamer {
    pub fn new(style: Style) -> Self {
        let shared = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        let (send, results) = mpsc::channel();
        // Leave a core for the frame loop.
        let count = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1)).clamp(1, 8);
        let workers = (0..count)
            .map(|_| {
                let (shared, send) = (shared.clone(), send.clone());
                std::thread::spawn(move || {
                    let (queue, bell) = &*shared;
                    loop {
                        let id = {
                            let mut q = queue.lock().unwrap();
                            loop {
                                if q.stop {
                                    return;
                                }
                                match q.jobs.pop() {
                                    Some(id) => break id,
                                    None => q = bell.wait(q).unwrap(),
                                }
                            }
                        };
                        if send.send((id, generate(style, id))).is_err() {
                            return;
                        }
                    }
                })
            })
            .collect();
        Streamer { style, shared, results, workers, centre: None, loaded: HashSet::new(), pending: HashSet::new() }
    }

    pub fn update(&mut self, camera: DVec3, renderer: &mut Renderer) {
        let cell = cell_at(camera);
        if self.centre != Some(cell) {
            self.centre = Some(cell);
            let far = |id: &ChunkId| id.distance(camera) > TIERS[id.tier as usize].radius * KEEP;
            let style = self.style;
            self.loaded.retain(|id| {
                let gone = far(id);
                if gone {
                    renderer.remove_chunk(style, *id);
                }
                !gone
            });

            let (queue, bell) = &*self.shared;
            let mut q = queue.lock().unwrap();
            // Whatever nobody has started on is planned again from here.
            for id in q.jobs.drain(..) {
                self.pending.remove(&id);
            }
            q.jobs = wanted(camera)
                .into_iter()
                .rev()
                .filter(|id| !self.loaded.contains(id) && !self.pending.contains(id))
                .collect();
            self.pending.extend(q.jobs.iter().copied());
            bell.notify_all();
        }
        for (id, geometry) in self.results.try_iter() {
            self.pending.remove(&id);
            // It may have been outrun while it was being generated.
            let near = id.distance(camera) <= TIERS[id.tier as usize].radius * KEEP;
            if near && renderer.add_chunk(self.style, id, &geometry) {
                self.loaded.insert(id);
            }
        }
    }

    pub fn is_settled(&self) -> bool {
        self.pending.is_empty()
    }
}

impl Drop for Streamer {
    fn drop(&mut self) {
        self.shared.0.lock().unwrap().stop = true;
        self.shared.1.notify_all();
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}
