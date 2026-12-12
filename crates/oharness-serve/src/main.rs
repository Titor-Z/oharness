//! OHarness 本地桥的命令行入口。
//!
//! 逻辑全在 `oharness_serve::server`，桌面壳复用同一份服务循环。

fn main() {
    if let Err(error) = oharness_serve::server::run(None) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
