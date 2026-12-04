use sdkm_util::path;
use sdkm_util::sdk::SdkId;

#[test]
fn test_get_exe_path() {
    let path = path::get_sdkm_home().unwrap();
    println!("{}", path.to_string_lossy())
}

#[test]
fn test_sdk_fmt() {
    println!("{}", SdkId::new("java"));
    println!("{}", SdkId::new("java").to_string());
    println!("{}", SdkId::new("Node").to_string());
}
