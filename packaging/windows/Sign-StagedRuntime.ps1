param(
    [string]$StagePath = "target\packages\windows\stage"
)

$ErrorActionPreference = "Stop"

function Write-GitHubOutput([string]$Name, [string]$Value) {
    if ($env:GITHUB_OUTPUT) {
        Add-Content -LiteralPath $env:GITHUB_OUTPUT -Value "$Name=$Value"
    }
}

$certificateBase64 = $env:WINDOWS_CODESIGN_PFX_BASE64
$certificatePassword = $env:WINDOWS_CODESIGN_PFX_PASSWORD
if (-not $certificateBase64 -and -not $certificatePassword) {
    if ($env:POTOO_SIGNING_REQUIRED -eq "true") {
        throw "Signed artifacts were requested, but Windows signing secrets are not configured."
    }
    Write-GitHubOutput "signed" "false"
    Write-GitHubOutput "thumbprint" ""
    Write-Host "Windows signing credentials are not configured; building unsigned installers."
    exit 0
}

if (-not $certificateBase64 -or -not $certificatePassword) {
    throw "Configure both WINDOWS_CODESIGN_PFX_BASE64 and WINDOWS_CODESIGN_PFX_PASSWORD."
}

$pfxPath = Join-Path $env:RUNNER_TEMP "potoo-windows-codesign.pfx"
$certificate = $null
$completed = $false

try {
    [System.IO.File]::WriteAllBytes($pfxPath, [Convert]::FromBase64String($certificateBase64))
    $securePassword = ConvertTo-SecureString $certificatePassword -AsPlainText -Force
    $imported = Import-PfxCertificate `
        -FilePath $pfxPath `
        -CertStoreLocation Cert:\CurrentUser\My `
        -Password $securePassword
    $certificate = $imported |
        Where-Object { $_.HasPrivateKey } |
        Select-Object -First 1
    if (-not $certificate) {
        throw "The PFX does not contain a usable code-signing private key."
    }

    $thumbprint = $certificate.Thumbprint
    Write-GitHubOutput "signed" "true"
    Write-GitHubOutput "thumbprint" $thumbprint

    $sdkRoot = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
    $signTools = Get-ChildItem -LiteralPath $sdkRoot -Filter "signtool.exe" -File -Recurse |
        Sort-Object -Property @{ Expression = { [version]$_.Directory.Parent.Name }; Descending = $true }
    $signTool = $signTools | Select-Object -First 1
    if (-not $signTool) {
        throw "SignTool was not found in the installed Windows SDK."
    }
    if ($env:GITHUB_PATH) {
        Add-Content -LiteralPath $env:GITHUB_PATH -Value $signTool.Directory.FullName
    }

    $stageRoot = (Resolve-Path -LiteralPath $StagePath).Path
    $extensions = @(".exe", ".dll", ".ocx", ".cpl", ".scr", ".sys")
    $binaries = Get-ChildItem -LiteralPath $stageRoot -File -Recurse |
        Where-Object { $extensions -contains $_.Extension.ToLowerInvariant() }
    if (-not $binaries) {
        throw "No Windows executables or libraries were found under $stageRoot."
    }

    $timestampUrl = $env:WINDOWS_CODESIGN_TIMESTAMP_URL
    if (-not $timestampUrl) {
        $timestampUrl = "http://timestamp.digicert.com"
    }

    foreach ($binary in $binaries) {
        Write-Host "Signing $($binary.Name)"
        & $signTool.FullName sign /sha1 $thumbprint /fd SHA256 /tr $timestampUrl /td SHA256 /d "Potoo IDE" $binary.FullName
        if ($LASTEXITCODE -ne 0) {
            throw "SignTool could not sign $($binary.FullName)."
        }
        & $signTool.FullName verify /pa /v $binary.FullName
        if ($LASTEXITCODE -ne 0) {
            throw "SignTool could not verify $($binary.FullName)."
        }
    }

    $completed = $true
}
finally {
    Remove-Item -LiteralPath $pfxPath -Force -ErrorAction SilentlyContinue
    if (-not $completed -and $certificate) {
        Remove-Item -LiteralPath "Cert:\CurrentUser\My\$($certificate.Thumbprint)" `
            -Force -ErrorAction SilentlyContinue
    }
}
