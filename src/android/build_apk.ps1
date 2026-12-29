# Sin opciones: app de prueba (se instala al lado de la publicada).
# -Final: la app de verdad, con su identidad y la clave de firma de siempre.
param([switch]$Final, [string]$AppId = "com.leonidamap.nativa.prueba", [int]$VersionCode = 4, [switch]$Debuggable)
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $root

$sdk = "$env:LOCALAPPDATA\Android\Sdk"
$bt  = "$sdk\build-tools\35.0.0"
$androidJar = "$sdk\platforms\android-35\android.jar"
$buildDir = Join-Path $root "build_apk"
$assetsDir = Join-Path $buildDir "assets"
$version = ([regex]'(?m)^version = "([^"]+)"').Match((Get-Content "Cargo.toml" -Raw)).Groups[1].Value
$label = "Leonida Map"
$extra = @(); if ($Debuggable -and -not $Final) { $extra = @("--debug-mode") }
if ($Final) { $AppId = "com.leonidamap.gtavi" } else { $label = "Leonida Map Prueba" }
$targetDir = Join-Path $root "target"
if ($Final) {
    # Compilacion aparte, sin rutas de esta computadora adentro
    $targetDir = Join-Path $root "target\final"
    $env:CARGO_TARGET_DIR = $targetDir
    $env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$env:USERPROFILE\.cargo=cargo", "--remap-path-prefix=$root=leonida",
        "-Clink-arg=-Wl,-z,max-page-size=16384") -join [char]0x1f
}

Write-Host "=== 1. Compilando Rust (arm64-v8a release) ==="
cargo build --release --offline --target aarch64-linux-android --lib
if ($LASTEXITCODE -ne 0) { throw "Fallo cargo build arm64-v8a" }

$soSrc = Join-Path $targetDir "aarch64-linux-android\release\libleonida_map_android.so"
if (-not (Test-Path $soSrc)) { throw "No se encontro $soSrc" }

Write-Host "=== 2. Preparando carpeta de build y assets ==="
if (Test-Path $buildDir) { Remove-Item -Recurse -Force $buildDir }
New-Item -ItemType Directory -Force -Path `
    "$buildDir\classes", `
    "$buildDir\dex", `
    "$assetsDir\movil", `
    "$assetsDir\icons", `
    "$assetsDir\fotos", `
    "$assetsDir\portadas", `
    "$assetsDir\fuentes" | Out-Null

# Datos minimos + geometria movil (datos/ es solo lectura, solo se copian)
Copy-Item "datos\pois.json", "datos\labels_es.json", "datos\streets.json", "datos\county_borders.json", "datos\i18n_en.json" "$assetsDir\"
Copy-Item "datos\icons\*" "$assetsDir\icons\" -Recurse
Copy-Item "datos\fotos\*" "$assetsDir\fotos\" -Recurse
if ($Final) {
    # Las fotos de otros sitios son solo para la copia del dueno
    node "..\Leonida Map Nativo\sin_fotos_web.cjs" "$assetsDir"
    if ($LASTEXITCODE -ne 0) { throw "Quedaron fotos de otros sitios" }
}
Copy-Item "datos\portadas\*" "$assetsDir\portadas\"
Copy-Item "datos_prueba\trofeos" "$assetsDir\trofeos" -Recurse
Copy-Item "datos_movil\*" "$assetsDir\movil\" -Recurse
Copy-Item "recursos\fuentes\Montserrat-SemiBold.ttf", "recursos\fuentes\Montserrat-Bold.ttf" "$assetsDir\fuentes\"

Write-Host "=== 3. Compilando recursos con aapt2 ==="
$manifest = Join-Path $buildDir "AndroidManifest.xml"
$xml = (Get-Content "android\AndroidManifest.xml" -Raw -Encoding UTF8).Replace('android:label="Leonida Map"', "android:label=`"$label`"")
# Las pruebas de actualizacion usan un servidor en la PC, sin https
if (-not $Final) { $xml = $xml.Replace('<application', '<application android:usesCleartextTraffic="true"') }
[System.IO.File]::WriteAllText($manifest, $xml)
& "$bt\aapt2.exe" compile --dir "android\res" -o "$buildDir\res.zip"
if ($LASTEXITCODE -ne 0) { throw "Fallo aapt2 compile" }

& "$bt\aapt2.exe" link `
    -o "$buildDir\base.apk" `
    -I $androidJar `
    --manifest $manifest `
    --rename-manifest-package $AppId `
    --auto-add-overlay `
    --min-sdk-version 26 `
    --target-sdk-version 35 `
    --version-code $VersionCode `
    --version-name $version @extra `
    --java "$buildDir\gen" `
    "$buildDir\res.zip"
if ($LASTEXITCODE -ne 0) { throw "Fallo aapt2 link" }

Write-Host "=== 4. Compilando MainActivity.java -> classes.dex ==="
$javaFiles = @(Get-ChildItem "android\src" -Recurse -Filter "*.java" | ForEach-Object { $_.FullName })
$genJava   = @(Get-ChildItem "$buildDir\gen" -Recurse -Filter "*.java" -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName })
$allJava   = $javaFiles + $genJava
& javac --release 17 -cp $androidJar -d "$buildDir\classes" @allJava
if ($LASTEXITCODE -ne 0) { throw "Fallo javac" }

$classFiles = Get-ChildItem "$buildDir\classes" -Recurse -Filter "*.class" | ForEach-Object { $_.FullName }
& "$bt\d8.bat" --min-api 26 --lib $androidJar --output "$buildDir\dex" @classFiles
if ($LASTEXITCODE -ne 0) { throw "Fallo d8" }

Write-Host "=== 5. Empaquetando assets (con barras POSIX /), .so y classes.dex ==="
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

$unaligned = Join-Path $buildDir "unaligned.apk"
Copy-Item "$buildDir\base.apk" $unaligned

$zip = [System.IO.Compression.ZipFile]::Open($unaligned, [System.IO.Compression.ZipArchiveMode]::Update)
try {
    function Add-ZipEntry($archive, $srcFile, $entryName, $storeUncompressed) {
        $level = if ($storeUncompressed) {
            [System.IO.Compression.CompressionLevel]::NoCompression
        } else {
            [System.IO.Compression.CompressionLevel]::Optimal
        }
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $srcFile, $entryName, $level) | Out-Null
    }

    Add-ZipEntry $zip "$buildDir\dex\classes.dex" "classes.dex" $false
    Add-ZipEntry $zip $soSrc "lib/arm64-v8a/libleonida_map_android.so" $false

    $storeExts = @(".jpg", ".jpeg", ".png", ".lz4", ".ttf")
    $baseLen = $assetsDir.Length + 1
    Get-ChildItem $assetsDir -Recurse -File | ForEach-Object {
        $rel = $_.FullName.Substring($baseLen).Replace('\', '/')
        $ext = $_.Extension.ToLowerInvariant()
        $uncomp = $storeExts -contains $ext
        Add-ZipEntry $zip $_.FullName "assets/$rel" $uncomp
    }
} finally {
    $zip.Dispose()
}

Write-Host "=== 6. Alineando y firmando ==="
& "$bt\zipalign.exe" -f -p 4 $unaligned "$buildDir\aligned.apk"
if ($LASTEXITCODE -ne 0) { throw "Fallo zipalign" }

$keystore = Join-Path $root "android\debug.keystore"
$alias = "androiddebugkey"; $env:LM_KS = "android"; $env:LM_KEY = "android"
if ($Final) {
    # Tu clave de firma: LM_KEYSTORE (archivo), LM_ALIAS, LM_STORE_PASS y LM_KEY_PASS
    $keystore = $env:LM_KEYSTORE; $alias = $env:LM_ALIAS; $env:LM_KS = $env:LM_STORE_PASS; $env:LM_KEY = $env:LM_KEY_PASS
    if (-not $keystore) { throw "Falta LM_KEYSTORE" }
}
if (-not (Test-Path $keystore)) {
    & keytool -genkeypair -v -keystore $keystore -storepass android -alias androiddebugkey -keypass android -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US"
    if ($LASTEXITCODE -ne 0) { throw "Fallo keytool" }
}

New-Item -ItemType Directory -Force -Path "resultados" | Out-Null
$outApk = Join-Path $root "resultados\$(if ($Final) { "Leonida-Map-$version" } else { "Leonida-Map-Prueba" }).apk"
& "$bt\apksigner.bat" sign `
    --v4-signing-enabled false `
    --ks $keystore `
    --ks-key-alias $alias `
    --ks-pass env:LM_KS `
    --key-pass env:LM_KEY `
    --out $outApk `
    "$buildDir\aligned.apk"
$ok = $LASTEXITCODE -eq 0
$env:LM_KS = $null; $env:LM_KEY = $null
if (-not $ok) { throw "Fallo apksigner" }

$mb = (Get-Item $outApk).Length / 1MB
Write-Host ("=== LISTO: {0} ({1:N2} MB) ===" -f $outApk, $mb)
