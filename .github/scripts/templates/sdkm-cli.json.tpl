{
    "version": "@VER@",
    "description": "Cross-platform SDK version manager (Java, Node.js, Python, Maven, Go...)",
    "homepage": "https://github.com/borenchan/sdkmate",
    "license": "Apache-2.0",
    "architecture": {
        "64bit": {
            "url": "https://github.com/borenchan/sdkmate/releases/download/v@VER@/sdkm-windows-x86_64.zip",
            "hash": "@SHA_WIN@"
        }
    },
    "bin": ".sdkm\\sdkm.exe",
    "persist": ".sdkm",
    "notes": "CLI-only build. Run 'sdkm init' in an elevated (admin) terminal to set up PATH and env vars. Use 'scoop update sdkm-cli' instead of 'sdkm self update'. For the desktop (GUI) edition install 'sdkm' instead (do not install both).",
    "checkver": {
        "github": "https://github.com/borenchan/sdkmate"
    },
    "autoupdate": {
        "architecture": {
            "64bit": {
                "url": "https://github.com/borenchan/sdkmate/releases/download/v$version/sdkm-windows-x86_64.zip"
            }
        }
    }
}