# dev.ps1
$env:CARGO_TARGET_DIR = "C:\Users\steve\.cargo-target\skimmatch"
uv run maturin develop
