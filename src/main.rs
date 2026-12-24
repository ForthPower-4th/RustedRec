fn main() -> anyhow::Result<()> {
    env_logger::init();
    rusted_rec::cli::run()
}
