// compiles the .slint files into rust at build time, using the fluent (winui 3) style.
fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("failed to compile the slint ui");
}
