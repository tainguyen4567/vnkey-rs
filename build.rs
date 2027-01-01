fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("assets/vnkey.ico", "1");
        let _ = res.compile();
    }
}
