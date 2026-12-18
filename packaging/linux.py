"""Bundle the Linux executable with a Unix execute bit even on a Windows host."""
import argparse
import tarfile
import tomllib
from pathlib import Path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    with args.binary.open("rb") as binary:
        header = binary.read(20)
    if header[:6] != b"\x7fELF\x02\x01" or header[18:] != b"\x3e\x00":
        parser.error("expected a 64-bit x86 Linux ELF binary")
    root = Path(__file__).resolve().parents[1]
    version = tomllib.loads((root / "Cargo.toml").read_text("utf-8"))["package"]["version"]
    name = f"GlyphWave-{version}-linux-x64"
    files = [args.binary, root / "assets/fonts/OFL.txt",
             root / "assets/figlet/LICENSES.md", root / "assets/glyphwave.png"]
    args.destination.mkdir(parents=True, exist_ok=True)
    path = args.destination / f"{name}.tar.gz"
    with tarfile.open(path, "w:gz") as bundle:
        for file in files:
            info = tarfile.TarInfo(f"{name}/{file.name}")
            info.size = file.stat().st_size
            info.mode = 0o755 if file == args.binary else 0o644
            with file.open("rb") as stream:
                bundle.addfile(info, stream)
    print(path)


if __name__ == "__main__":
    main()
