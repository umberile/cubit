//! Compiles the GLSL shaders to SPIR-V so the finished executable is self-contained.

use glslang::{
    Compiler, CompilerOptions, Program, Shader, ShaderInput, ShaderMessage, ShaderSource, ShaderStage,
    SourceLanguage, SpirvVersion, Target, VulkanVersion,
};
use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=shaders");
    let out = env::var("OUT_DIR").unwrap();
    let common = fs::read_to_string("shaders/common.glsl").unwrap();
    let compiler = Compiler::acquire().expect("glslang");

    for entry in fs::read_dir("shaders").unwrap() {
        let path = entry.unwrap().path();
        let stage = match path.extension().and_then(|e| e.to_str()) {
            Some("vert") => ShaderStage::Vertex,
            Some("frag") => ShaderStage::Fragment,
            _ => continue,
        };
        let name = path.file_name().unwrap().to_str().unwrap();
        let text = fs::read_to_string(&path).unwrap().replace("#include \"common.glsl\"", &common);
        let source = ShaderSource::from(text);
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
        fs::write(Path::new(&out).join(format!("{name}.spv")), bytes).unwrap();
    }
}
