# Isora for Android: the engine in Blood, the window in Java, and the signed APK. No Gradle.
#   .\android\build.ps1 -Key <keystore.jks> -Pass <file with its password> -Out Isora.apk
# It needs, by environment variables:
#   ANDROID_NDK_HOME     NDK r30
#   ANDROID_BUILD_TOOLS  the folder with aapt2.exe, zipalign.exe and lib\d8.jar (36.1)
#   ANDROID_PLATFORM     the folder with android.jar (API 36)
#   JAVA_HOME            a JDK 21
# and `blood` and `node` in the PATH.
param([Parameter(Mandatory)] [string] $Key, [Parameter(Mandatory)] [string] $Pass, [Parameter(Mandatory)] [string] $Out, [string] $Work = "$env:TEMP\isora-android")
$here = $PSScriptRoot
$root = Split-Path $here
$bt = $env:ANDROID_BUILD_TOOLS; $jar = "$env:ANDROID_PLATFORM\android.jar"; $jdk = "$env:JAVA_HOME\bin"
foreach ($f in "$bt\aapt2.exe", $jar, "$jdk\javac.exe", "$env:ANDROID_NDK_HOME\source.properties", $Key, $Pass) { if (-not (Test-Path $f)) { throw "Missing: $f" } }
function Step($name) { if ($LASTEXITCODE) { throw "It failed: $name" } }
if (Test-Path $Work) { Remove-Item $Work -Recurse -Force -Confirm:$false }
New-Item -ItemType Directory -Force "$Work\gen", "$Work\cls", "$Work\dex", "$Work\blood\apps" | Out-Null

# The engine, in a workspace without the programs for Windows.
node "$here\enlaces.mjs" $root; Step 'enlaces'
$null = robocopy "$root\engine" "$Work\blood\engine" /E /XD .blood
$null = robocopy "$root\apps\movil" "$Work\blood\apps\movil" /E /XD .blood
Copy-Item "$here\workspace.blood" "$Work\blood\workspace.blood"
Push-Location "$Work\blood"
blood --no-color build apps/movil --release --target android-arm64 --emit cdylib -o "$Work\libisora.so"
Pop-Location
Step 'blood'

# What a copy of the program has to carry: its licence and those of others.
New-Item -ItemType Directory -Force "$Work\assets" | Out-Null
Copy-Item "$here\licences.txt" "$Work\assets\licences.txt"

# The window.
& "$bt\aapt2.exe" compile --dir "$here\res" -o "$Work\res.zip"; Step 'aapt2 compile'
& "$bt\aapt2.exe" link -I $jar --manifest "$here\AndroidManifest.xml" --java "$Work\gen" -o "$Work\base.apk" -A "$Work\assets" --auto-add-overlay "$Work\res.zip"; Step 'aapt2 link'
$src = @(Get-ChildItem "$here\src", "$Work\gen" -Recurse -Filter *.java | ForEach-Object { $_.FullName })
& "$jdk\javac.exe" -encoding UTF-8 --release 11 -XDsuppressNotes -nowarn -Xlint:-options -cp $jar -d "$Work\cls" $src; Step 'javac'
$cls = @(Get-ChildItem "$Work\cls" -Recurse -Filter *.class | ForEach-Object { $_.FullName })
& "$jdk\java.exe" -cp "$bt\lib\d8.jar" com.android.tools.r8.D8 --release --min-api 28 --lib $jar --output "$Work\dex" $cls; Step 'd8'

# Together. The engine is not compressed, so that Android maps it without a copy.
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$z = [IO.Compression.ZipFile]::Open("$Work\base.apk", 'Update')
[void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($z, "$Work\dex\classes.dex", 'classes.dex', 'Optimal')
$z.Dispose()
New-Item -ItemType Directory -Force "$Work\so\lib\arm64-v8a" | Out-Null
Copy-Item "$Work\libisora.so" "$Work\so\lib\arm64-v8a\libisora.so"
& "$jdk\jar.exe" --update --file "$Work\base.apk" --no-compress --no-manifest -C "$Work\so" lib/arm64-v8a/libisora.so; Step 'jar'
if (Test-Path $Out) { Remove-Item $Out -Confirm:$false }
& "$bt\zipalign.exe" -P 16 4 "$Work\base.apk" "$Work\aligned.apk"; Step 'zipalign'
& "$jdk\java.exe" -jar "$bt\lib\apksigner.jar" sign --ks $Key --ks-pass "file:$Pass" --ks-key-alias isora --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true --v4-signing-enabled false --out $Out "$Work\aligned.apk"; Step 'apksigner'
& "$jdk\java.exe" -jar "$bt\lib\apksigner.jar" verify --min-sdk-version 28 $Out; Step 'verify'
$seen = @(& "$bt\zipalign.exe" -c -v -P 16 4 $Out); Step 'zipalign -c'
# Android refuses to install it if these two are compressed, and zipalign does not mind.
foreach ($f in 'lib/arm64-v8a/libisora.so', 'resources.arsc') { if (-not ($seen -match "$f \(OK\)")) { throw "It could not be installed: $f is compressed or not aligned" } }
"$([math]::Round((Get-Item $Out).Length / 1KB)) KB: $Out"
