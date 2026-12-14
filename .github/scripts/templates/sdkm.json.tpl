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
    "notes": "Run 'sdkm init' in an elevated (admin) terminal to set up PATH and env vars. Use 'scoop update sdkm' instead of 'sdkm self update'.",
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