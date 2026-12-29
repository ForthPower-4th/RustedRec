pub mod cli;
pub mod database;
pub mod geometry;
pub mod image_util;
pub mod level;
pub mod lingo;
pub mod render;
pub mod util;
fn main() -> anyhow::Result<()> {
    render::gpu::prewarm_gpu_context();
    env_logger::init();
    cli::run()
}
