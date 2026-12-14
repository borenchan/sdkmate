{
    "version": "@VER@",
    "description": "Cross-platform SDK version manager with desktop GUI (Java, Node.js, Python, Maven, Go...)",
    "homepage": "https://github.com/borenchan/sdkmate",
    "license": "Apache-2.0",
    "architecture": {
        "64bit": {
            "url": "https://github.com/borenchan/sdkmate/releases/download/v@VER@/sdkm-desktop-windows-x86_64.zip",
            "hash": "@SHA_DWIN@"
        }
    },
    "bin": [
        ".sdkm\\sdkm.exe",
        ".sdkm\\sdkm-gui.exe"
    ],
    "persist": ".sdkm",
    "notes": "Desktop edition (CLI + GUI). Run 'sdkm init' in an elevated (admin) terminal to set up PATH and env vars; launch the GUI with 'sdkm-gui'. Use 'scoop update sdkm' instead of 'sdkm self update'. For CLI-only install 'sdkm-cli' instead (do not install both).",
    "checkver": {
        "github": "https://github.com/borenchan/sdkmate"
    },
    "autoupdate": {
        "architecture": {
            "64bit": {
                "url": "https://github.com/borenchan/sdkmate/releases/download/v$version/sdkm-desktop-windows-x86_64.zip"
            }
        }
    }
}