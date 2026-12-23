use rusted_rec::diagnostics;

fn main() -> std::io::Result<()> {
    env_logger::init();
    diagnostics::run()
}
