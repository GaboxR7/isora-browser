# Assembles a short-path workspace (engine, apps and Blood's own ui/abi packages
# from the official source archive) and runs a blood command in it.
#   tools\build.ps1 -BloodSource <unpacked blood-0.0.21 folder> -WorkDir <short folder> check
param([string] $BloodSource, [string] $WorkDir)
$BloodArgs = $args
if (-not $BloodSource -or -not $WorkDir) { throw 'Pass -BloodSource and -WorkDir.' }
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
New-Item -ItemType Directory -Force $WorkDir | Out-Null
foreach ($d in 'engine', 'apps') { $null = robocopy "$root\$d" "$WorkDir\$d" /MIR /XD .blood }
foreach ($d in 'ui', 'abi', 'verify') { $null = robocopy "$BloodSource\pkg\$d" "$WorkDir\pkg\$d" /MIR }
Copy-Item "$PSScriptRoot\ui_hook.blood" "$WorkDir\pkg\ui\window\" -Force
$members = '"engine/*", "apps/*", "pkg/abi", "pkg/verify", "pkg/ui", "pkg/ui/app", "pkg/ui/authority", "pkg/ui/doc", "pkg/ui/handoff", "pkg/ui/render_plan", "pkg/ui/tokens"'
[IO.File]::WriteAllText("$WorkDir\workspace.blood", "Workspace {`n    members: [$members]`n}`n")
# The Rust bridge: build it, then let the linker and the tests find it.
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "$WorkDir\cargo"
# Calls only to where a function starts, and returns only to where they came from.
# The program does not say in whose folders it was built.
$env:RUSTFLAGS = "-Ccontrol-flow-guard -Clink-arg=/CETCOMPAT --remap-path-prefix=$env:USERPROFILE\.cargo=cargo --remap-path-prefix=$env:USERPROFILE\.rustup=rustup --remap-path-prefix=$root=isora --remap-path-prefix=$WorkDir=work"
& cargo build --release --quiet --manifest-path "$root\bridge\Cargo.toml"
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
New-Item -ItemType Directory -Force "$WorkDir\lib" | Out-Null
Copy-Item "$WorkDir\cargo\release\bloodbridge.lib" "$WorkDir\lib\" -Force
# The program of the cells goes next to the browser's.
Copy-Item "$WorkDir\cargo\release\celda.exe" "$WorkDir\ISORA.celda.exe" -Force
# Windows' libraries are only looked for in its own folder.
Remove-Item env:RUSTFLAGS
$env:LINK = "/LIBPATH:$WorkDir\lib advapi32.lib /DEPENDENTLOADFLAG:0x800 /GUARD:CF /CETCOMPAT"
# What Windows calls back is found by its name (`heard.blood`).
if ($BloodArgs[0] -eq 'build') { $env:LINK += -join ('ask', 'keep', 'drop', 'heard', 'args', 'tongue', 'version', 'no', 'yes', 'none', 'shell' | ForEach-Object { " /EXPORT:isora_$_" }) }
Push-Location $WorkDir
try { $ErrorActionPreference = 'Continue'; & blood @BloodArgs; $code = $LASTEXITCODE } finally { Pop-Location }
exit $code
