[CmdletBinding()]
param(
    [ValidateSet("all", "cliproxyapi", "management_center")]
    [string] $Component = "all",

    [string] $ManifestPath = (Join-Path $PSScriptRoot "..\manifests\components.lock.json")
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$Expected = @{
    cliproxyapi = @{
        repository = "router-for-me/CLIProxyAPI"
        tag = "v7.2.74"
        version = "7.2.74"
        asset = "CLIProxyAPI_7.2.74_darwin_aarch64.tar.gz"
        platform = "macos"
        architecture = "arm64"
        archive_format = "tar.gz"
        archive_entry = "cli-proxy-api"
        sha256 = "a3322962f0885a32b503eda6fec59e963a50543aa4e51d2167484b9f38d47886"
        installed_sha256 = "5f726bc571a5a777c2a8a72577f98caf56c9d30f166aa1d051ec6afe933983e6"
        destination = "src-tauri/binaries/cli-proxy-api-aarch64-apple-darwin"
    }
    management_center = @{
        repository = "router-for-me/Cli-Proxy-API-Management-Center"
        tag = "v1.18.3"
        version = "1.18.3"
        asset = "management.html"
        platform = "any"
        architecture = "any"
        archive_format = "none"
        sha256 = "941a49a619a719a59e4c7917c6888a53eb3f41a4fa2fbb5c1cc94f2d1fc9cd4b"
        destination = "src-tauri/resources/management.html"
    }
}

function Assert-Equal {
    param(
        [string] $Name,
        [AllowNull()] $Actual,
        [AllowNull()] $Required
    )

    if ([string] $Actual -cne [string] $Required) {
        throw "Locked component field '$Name' does not match the trusted value."
    }
}

function Assert-LockedComponent {
    param(
        [string] $Name,
        $Definition
    )

    if (-not $Expected.ContainsKey($Name)) {
        throw "Unsupported locked component '$Name'."
    }

    foreach ($field in $Expected[$Name].Keys) {
        $property = $Definition.PSObject.Properties[$field]
        if ($null -eq $property) {
            throw "Locked component '$Name' is missing field '$field'."
        }
        Assert-Equal "$Name.$field" $property.Value $Expected[$Name][$field]
    }

    if ($Definition.sha256 -notmatch '^[0-9a-f]{64}$') {
        throw "Locked component '$Name' has an invalid SHA-256 value."
    }
}

function Get-DownloadUri {
    param($Definition)

    $uri = [Uri]::new(
        "https://github.com/$($Definition.repository)/releases/download/$($Definition.tag)/$($Definition.asset)"
    )
    if ($uri.Scheme -cne "https" -or $uri.Host -cne "github.com") {
        throw "Refusing non-GitHub release URL."
    }
    $uri
}

function Invoke-LockedDownload {
    param(
        [Uri] $Uri,
        [string] $OutputPath
    )

    $previousProtocol = [Net.ServicePointManager]::SecurityProtocol
    try {
        [Net.ServicePointManager]::SecurityProtocol =
            $previousProtocol -bor [Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest -Uri $Uri -OutFile $OutputPath -UseBasicParsing
    }
    finally {
        [Net.ServicePointManager]::SecurityProtocol = $previousProtocol
    }
}

function Assert-Sha256 {
    param(
        [string] $Path,
        [string] $ExpectedHash
    )

    $actual = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -cne $ExpectedHash) {
        throw "SHA-256 mismatch for '$Path': expected $ExpectedHash, received $actual."
    }
}

function Assert-SafeTarEntries {
    param([string] $ArchivePath)

    $entries = @(& tar -tzf $ArchivePath)
    if ($LASTEXITCODE -ne 0) {
        throw "Unable to inspect archive '$ArchivePath'."
    }

    foreach ($entry in $entries) {
        $normalized = ([string] $entry).Replace('\', '/')
        $segments = @($normalized.Split('/') | Where-Object { $_ -ne "" })
        if (
            [string]::IsNullOrWhiteSpace($normalized) -or
            $normalized.StartsWith('/') -or
            $normalized -match '^[A-Za-z]:' -or
            $segments -contains '..'
        ) {
            throw "Unsafe archive entry '$entry'."
        }
    }
}

function Assert-MachOArm64 {
    param([string] $Path)

    $stream = [IO.File]::OpenRead($Path)
    try {
        $header = New-Object byte[] 8
        if ($stream.Read($header, 0, $header.Length) -ne $header.Length) {
            throw "CLIProxyAPI binary is too short to be a Mach-O executable."
        }
    }
    finally {
        $stream.Dispose()
    }

    $thin64LittleEndianMagic = @(0xcf, 0xfa, 0xed, 0xfe)
    $arm64CpuTypeLittleEndian = @(0x0c, 0x00, 0x00, 0x01)
    for ($index = 0; $index -lt 4; $index++) {
        if ($header[$index] -ne $thin64LittleEndianMagic[$index]) {
            throw "CLIProxyAPI asset is not a thin 64-bit little-endian Mach-O binary."
        }
        if ($header[$index + 4] -ne $arm64CpuTypeLittleEndian[$index]) {
            throw "CLIProxyAPI asset is not built for macOS ARM64."
        }
    }
}

function Expand-CLIProxyArchive {
    param(
        [string] $ArchivePath,
        [string] $ArchiveEntry,
        [string] $WorkDirectory
    )

    Assert-SafeTarEntries $ArchivePath
    $extractDirectory = Join-Path $WorkDirectory "expanded"
    New-Item -ItemType Directory -Path $extractDirectory | Out-Null
    & tar -xzf $ArchivePath -C $extractDirectory
    if ($LASTEXITCODE -ne 0) {
        throw "Unable to extract '$ArchivePath'."
    }

    $matches = @(
        Get-ChildItem -LiteralPath $extractDirectory -Recurse -File |
            Where-Object { $_.Name -ceq $ArchiveEntry }
    )
    if ($matches.Count -ne 1) {
        throw "Expected exactly one '$ArchiveEntry' executable in the archive."
    }

    Assert-MachOArm64 $matches[0].FullName
    $matches[0].FullName
}

function Stage-Install {
    param(
        [string] $Source,
        [string] $Destination,
        [switch] $Executable
    )

    $parent = Split-Path -Parent $Destination
    New-Item -ItemType Directory -Path $parent -Force | Out-Null
    $staged = Join-Path $parent (".{0}.{1}.staged" -f ([IO.Path]::GetFileName($Destination)), [Guid]::NewGuid())
    Copy-Item -LiteralPath $Source -Destination $staged
    $runningOnMacOS =
        $PSVersionTable.PSEdition -ceq "Core" -and
        [Runtime.InteropServices.RuntimeInformation]::IsOSPlatform(
            [Runtime.InteropServices.OSPlatform]::OSX
        )
    if ($Executable -and $runningOnMacOS) {
        & chmod 755 -- $staged
        if ($LASTEXITCODE -ne 0) {
            throw "Unable to mark staged sidecar executable."
        }
    }
    $staged
}

$manifestFullPath = [IO.Path]::GetFullPath($ManifestPath)
$repositoryRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$manifest = Get-Content -LiteralPath $manifestFullPath -Raw | ConvertFrom-Json
Assert-Equal "schema_version" $manifest.schema_version 1

$selected = if ($Component -ceq "all") {
    @("cliproxyapi", "management_center")
} else {
    @($Component)
}

$workDirectory = Join-Path ([IO.Path]::GetTempPath()) ("veyxis-components-{0}" -f [Guid]::NewGuid())
$prepared = @()
$installRecords = @()

try {
    New-Item -ItemType Directory -Path $workDirectory | Out-Null

    foreach ($name in $selected) {
        $definitionProperty = $manifest.components.PSObject.Properties[$name]
        if ($null -eq $definitionProperty) {
            throw "Manifest does not define '$name'."
        }
        $definition = $definitionProperty.Value
        Assert-LockedComponent $name $definition

        $downloadPath = Join-Path $workDirectory $definition.asset
        Invoke-LockedDownload (Get-DownloadUri $definition) $downloadPath
        Assert-Sha256 $downloadPath $definition.sha256

        $source = if ($name -ceq "cliproxyapi") {
            Expand-CLIProxyArchive $downloadPath $definition.archive_entry $workDirectory
        } else {
            $downloadPath
        }
        if ($name -ceq "cliproxyapi") {
            Assert-Sha256 $source $definition.installed_sha256
        }

        $destination = [IO.Path]::GetFullPath((Join-Path $repositoryRoot $definition.destination))
        $expectedDestination = [IO.Path]::GetFullPath(
            (Join-Path $repositoryRoot $Expected[$name].destination)
        )
        Assert-Equal "$name.resolved_destination" $destination $expectedDestination

        $prepared += [PSCustomObject]@{
            Name = $name
            Source = $source
            Destination = $destination
            Staged = $null
        }
    }

    # Nothing under src-tauri is touched until every selected download has
    # passed repository, tag, asset, hash, archive and architecture checks.
    foreach ($item in $prepared) {
        $item.Staged = Stage-Install `
            $item.Source `
            $item.Destination `
            -Executable:($item.Name -ceq "cliproxyapi")
    }

    foreach ($item in $prepared) {
        $existed = Test-Path -LiteralPath $item.Destination -PathType Leaf
        $backup = "$($item.Destination).veyxis-backup-$([Guid]::NewGuid())"
        $record = [PSCustomObject]@{
            Destination = $item.Destination
            Backup = $backup
            Existed = $existed
            Installed = $false
        }
        $installRecords += $record

        if ($existed) {
            [IO.File]::Replace($item.Staged, $item.Destination, $backup, $true)
        } else {
            [IO.File]::Move($item.Staged, $item.Destination)
        }
        $record.Installed = $true
        Write-Host "Installed locked $($item.Name) asset at $($item.Destination)"
    }

    foreach ($record in $installRecords) {
        if ($record.Existed -and (Test-Path -LiteralPath $record.Backup)) {
            Remove-Item -LiteralPath $record.Backup -Force -ErrorAction SilentlyContinue
        }
    }
}
catch {
    $originalError = $_
    for ($recordIndex = $installRecords.Count - 1; $recordIndex -ge 0; $recordIndex--) {
        $record = $installRecords[$recordIndex]
        if (-not $record.Installed) {
            continue
        }
        try {
            if ($record.Existed -and (Test-Path -LiteralPath $record.Backup)) {
                [IO.File]::Replace($record.Backup, $record.Destination, $null, $true)
            } elseif (-not $record.Existed -and (Test-Path -LiteralPath $record.Destination)) {
                Remove-Item -LiteralPath $record.Destination -Force
            }
        }
        catch {
            Write-Error "Rollback failed for '$($record.Destination)': $_" -ErrorAction Continue
        }
    }
    throw $originalError
}
finally {
    foreach ($item in $prepared) {
        if ($null -ne $item.Staged -and (Test-Path -LiteralPath $item.Staged)) {
            Remove-Item -LiteralPath $item.Staged -Force -ErrorAction SilentlyContinue
        }
    }
    if (Test-Path -LiteralPath $workDirectory) {
        Remove-Item -LiteralPath $workDirectory -Recurse -Force -ErrorAction SilentlyContinue
    }
}
