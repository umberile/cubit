//! Keeps one style of the city around the camera loaded, generating it on worker threads.

use cubit_render::Renderer;
use cubit_world::measure::cell_at;
use cubit_world::{generate, stream::KEEP, wanted, wants, ChunkGeometry, ChunkId, Edits, Style, TIERS};
use glam::{DVec3, IVec3};
use std::collections::{HashMap, HashSet};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::thread::JoinHandle;

#[derive(Default)]
struct Queue {
    /// Furthest first, so that workers take the nearest from the end.
    jobs: Vec<ChunkId>,
    /// What players have changed, as of now.
    edits: Arc<Edits>,
    stop: bool,
}

pub struct Streamer {
    pub style: Style,
    shared: Arc<(Mutex<Queue>, Condvar)>,
    /// Each with the revision of the changes it was made with.
    results: mpsc::Receiver<(ChunkId, u64, ChunkGeometry)>,
    workers: Vec<JoinHandle<()>>,
    centre: Option<IVec3>,
    loaded: HashSet<ChunkId>,
    /// Taken by a worker or waiting to be.
    pending: HashSet<ChunkId>,
    edits: Arc<Edits>,
    /// The last change in chunks that a worker may have been busy with at the time.
    changed: HashMap<ChunkId, u64>,
    /// Changed, but there was no room for the new version yet.
    behind: Vec<ChunkId>,
}

impl Streamer {
    pub fn new(style: Style, edits: Arc<Edits>) -> Self {
        let queue = Queue { edits: edits.clone(), ..Default::default() };
        let shared = Arc::new((Mutex::new(queue), Condvar::new()));
        let (send, results) = mpsc::channel();
        // Leave a core for the frame loop.
        let count = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1)).clamp(1, 8);
        let workers = (0..count)
            .map(|_| {
                let (shared, send) = (shared.clone(), send.clone());
                std::thread::spawn(move || {
                    let (queue, bell) = &*shared;
                    loop {
                        let (id, edits) = {
                            let mut q = queue.lock().unwrap();
                            loop {
                                if q.stop {
                                    return;
                                }
                                match q.jobs.pop() {
                                    Some(id) => break (id, q.edits.clone()),
                                    None => q = bell.wait(q).unwrap(),
                                }
                            }
                        };
                        if send.send((id, edits.revision, generate(style, id, &edits))).is_err() {
                            return;
                        }
                    }
                })
            })
            .collect();
        Streamer {
            style,
            shared,
            results,
            workers,
            centre: None,
            loaded: HashSet::new(),
            pending: HashSet::new(),
            edits,
            changed: HashMap::new(),
            behind: Vec::new(),
        }
    }

    /// Shows changes in these cells from the next picture on.
    pub fn change(&mut self, edits: &Arc<Edits>, cells: &[IVec3], renderer: &mut Renderer) {
        self.edits = edits.clone();
        self.shared.0.lock().unwrap().edits = edits.clone();
        let chunks: HashSet<_> = cells
            .iter()
            .flat_map(|c| (0..TIERS.len()).map(|t| ChunkId { tier: t as u8, coord: c.div_euclid(IVec3::splat(TIERS[t].cells)) }))
            .collect();
        for id in chunks {
            if self.pending.contains(&id) {
                self.changed.insert(id, edits.revision);
            } else if self.loaded.contains(&id) {
                self.replace(id, renderer);
            }
        }
    }

    fn replace(&mut self, id: ChunkId, renderer: &mut Renderer) {
        if !renderer.replace_chunk(self.style, id, &generate(self.style, id, &self.edits)) {
            self.behind.push(id);
        }
    }

    pub fn update(&mut self, camera: DVec3, renderer: &mut Renderer) {
        let cell = cell_at(camera);
        if self.centre != Some(cell) {
            self.centre = Some(cell);
            let style = self.style;
            self.loaded.retain(|id| {
                let gone = !wants(camera, *id, KEEP);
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
        for id in std::mem::take(&mut self.behind) {
            if self.loaded.contains(&id) {
                self.replace(id, renderer);
            }
        }
        for (id, revision, mut geometry) in self.results.try_iter() {
            self.pending.remove(&id);
            if is_late(&mut self.changed, id, revision) {
                // It takes a fraction of a millisecond, and nobody should see the old one.
                geometry = generate(self.style, id, &self.edits);
            }
            // It may have been outrun while it was being generated.
            if wants(camera, id, KEEP) && renderer.add_chunk(self.style, id, &geometry) {
                self.loaded.insert(id);
            }
        }
    }

    pub fn is_settled(&self) -> bool {
        self.pending.is_empty()
    }
}

/// Whether what a worker made no longer holds, because the chunk was changed meanwhile.
fn is_late(changed: &mut HashMap<ChunkId, u64>, id: ChunkId, revision: u64) -> bool {
    changed.remove(&id).is_some_and(|since| revision < since)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_that_was_overtaken_by_a_change_is_done_again() {
        let id = |x| ChunkId { tier: 0, coord: IVec3::new(x, 0, 0) };
        let mut changed = HashMap::from([(id(1), 5), (id(2), 5)]);
        assert!(!is_late(&mut changed, id(0), 1), "nothing was changed there");
        assert!(is_late(&mut changed, id(1), 4));
        assert!(!is_late(&mut changed, id(2), 5), "the change was already in it");
        assert!(changed.is_empty());
    }
}
