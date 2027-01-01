//! Compiles the GLSL shaders to SPIR-V so the finished executable is self-contained.

use glslang::{
    Compiler, CompilerOptions, Program, Shader, ShaderInput, ShaderMessage, ShaderSource, ShaderStage,
    SourceLanguage, SpirvVersion, Target, VulkanVersion,
};
use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=shaders");
    let out = env::var("OUT_DIR").unwrap();
    let compiler = Compiler::acquire().expect("glslang");
    compile_folder(compiler, Path::new("shaders"), Path::new(&out));
}

/// Compiles `shaders/a/b.frag` to `a_b.frag.spv`.
fn compile_folder(compiler: &Compiler, folder: &Path, out: &Path) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            compile_folder(compiler, &path, out);
            continue;
        }
        let stage = match path.extension().and_then(|e| e.to_str()) {
            Some("vert") => ShaderStage::Vertex,
            Some("frag") => ShaderStage::Fragment,
            Some("comp") => ShaderStage::Compute,
            _ => continue,
        };
        let parts: Vec<_> = path.strip_prefix("shaders").unwrap().iter().map(|p| p.to_str().unwrap()).collect();
        let name = parts.join("_");
        let source = ShaderSource::from(read_with_includes(&path));
        let options = CompilerOptions {
            source_language: SourceLanguage::GLSL,
            target: Target::Vulkan { version: VulkanVersion::Vulkan1_3, spirv_version: SpirvVersion::SPIRV1_6 },
            version_profile: None,
            messages: ShaderMessage::DEFAULT,
        };
        let input = ShaderInput::new(&source, stage, &options, None::<&[(&str, Option<&str>)]>, None)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let shader = Shader::new(compiler, input).parse().unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut program = Program::new(compiler);
        program.add_shader(&shader);
        let code = program.compile(stage).unwrap_or_else(|e| panic!("{name}: {e}"));
        let bytes: Vec<u8> = code.iter().flat_map(|w| w.to_le_bytes()).collect();
        fs::write(out.join(format!("{name}.spv")), bytes).unwrap();
    }
}

/// Replaces `#include "x"` with the file `shaders/x`, and keeps line numbers in errors useful.
fn read_with_includes(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut out = String::new();
    for (i, line) in text.lines().enumerate() {
        match line.strip_prefix("#include \"").and_then(|l| l.strip_suffix('"')) {
            Some(name) => {
                out += "#line 1\n";
                out += &read_with_includes(&Path::new("shaders").join(name));
                out += &format!("#line {}\n", i + 2);
            }
            None => {
                out += line;
                out.push('\n');
            }
        }
    }
    out
}
