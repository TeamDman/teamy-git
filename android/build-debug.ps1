param(
    [Parameter(Mandatory)][string]$SdkRoot,
    [string]$OutputDirectory = (Join-Path $PSScriptRoot 'build'),
    [string]$DebugKeystore,
    [string]$JavaBin = (Split-Path (Get-Command javac -ErrorAction Stop).Source)
)
$ErrorActionPreference = 'Stop'
$sdk = (Resolve-Path -LiteralPath $SdkRoot).Path
$androidJar = Join-Path $sdk 'platforms/android-35/android.jar'
$tools = Join-Path $sdk 'build-tools/35.0.0'
if (!(Test-Path -LiteralPath $androidJar) -or !(Test-Path -LiteralPath (Join-Path $tools 'lib/d8.jar'))) {
    throw 'Android SDK platform and build-tools 35.0.0 must already be installed.'
}
function Run-Tool([string]$Tool, [string[]]$ToolArgs) {
    & $Tool @ToolArgs
    if ($LASTEXITCODE) { throw "Build tool failed: $([IO.Path]::GetFileName($Tool))" }
}
$out = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDirectory)
$work = Join-Path $out ('build-' + [Guid]::NewGuid().ToString('N'))
$classes = Join-Path $work 'classes'
$dex = Join-Path $work 'dex'
New-Item -ItemType Directory -Path $classes,$dex -Force | Out-Null
try {
    $key = if ($DebugKeystore) { (Resolve-Path -LiteralPath $DebugKeystore).Path } else { Join-Path $work 'local-test.keystore' }
    if (!$DebugKeystore) {
        Run-Tool (Join-Path $JavaBin 'keytool.exe') @('-genkeypair','-keystore',$key,'-storepass','android',
            '-keypass','android','-alias','androiddebugkey','-keyalg','RSA','-keysize','2048',
            '-validity','3650','-dname','CN=Teamy Git local test','-noprompt')
    }
    $sources = @(Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot 'src/main/java') -Recurse -Filter '*.java' | Select-Object -ExpandProperty FullName)
    Run-Tool (Join-Path $JavaBin 'javac.exe') (@('--release','8','-encoding','UTF-8','-classpath',$androidJar,'-d',$classes) + $sources)
    $classJar = Join-Path $work 'classes.jar'
    Run-Tool (Join-Path $JavaBin 'jar.exe') @('--create','--file',$classJar,'-C',$classes,'.')
    $java = Join-Path $JavaBin 'java.exe'
    Run-Tool $java @('-Xmx384m','-cp',(Join-Path $tools 'lib/d8.jar'),'com.android.tools.r8.D8',
        '--min-api','26','--lib',$androidJar,'--output',$dex,$classJar)
    $unsigned = Join-Path $work 'unsigned.apk'
    $aapt2 = Join-Path $tools 'aapt2.exe'
    Run-Tool $aapt2 @('link','-I',$androidJar,'--manifest',(Join-Path $PSScriptRoot 'AndroidManifest.xml'),
        '--min-sdk-version','26','--target-sdk-version','35','-o',$unsigned)
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::Open($unsigned, [IO.Compression.ZipArchiveMode]::Update)
    try { [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, (Join-Path $dex 'classes.dex'), 'classes.dex') | Out-Null }
    finally { $zip.Dispose() }
    $aligned = Join-Path $work 'aligned.apk'
    Run-Tool (Join-Path $tools 'zipalign.exe') @('-f','4',$unsigned,$aligned)
    $apk = Join-Path $work 'teamy-git-android-0.1.8.apk'
    $signer = Join-Path $tools 'lib/apksigner.jar'
    Run-Tool $java @('-jar',$signer,'sign','--ks',$key,'--ks-key-alias','androiddebugkey',
        '--ks-pass','pass:android','--key-pass','pass:android','--out',$apk,$aligned)
    Run-Tool $java @('-jar',$signer,'verify','--verbose',$apk)
    Run-Tool $aapt2 @('dump','badging',$apk)
    $published = Join-Path $out (Split-Path -Leaf $apk)
    if (Test-Path -LiteralPath $published) { throw "Output already exists: $published" }
    Move-Item -LiteralPath $apk -Destination $published
    Get-FileHash -LiteralPath $published -Algorithm SHA256
} finally {
    $resolvedOutput = [IO.Path]::GetFullPath($out).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    $resolvedWork = (Resolve-Path -LiteralPath $work).Path
    if (!$resolvedWork.StartsWith($resolvedOutput, [StringComparison]::OrdinalIgnoreCase) -or (Split-Path -Leaf $resolvedWork) -notmatch '^build-[0-9a-f]{32}$') { throw 'Unexpected build path.' }
    Remove-Item -LiteralPath $resolvedWork -Recurse -Force
}
