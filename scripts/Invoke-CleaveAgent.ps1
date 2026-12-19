# PowerShell 7. Run JSONL sequentially so a failed edit never triggers a later save.
#Requires -Version 7.0
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Requests,
    [string[]]$Inputs = @(),
    [string]$OutputDirectory,
    [string]$OutputFile,
    [string]$ProjectId,
    [switch]$Library,
    [string]$Executable = (Join-Path $PSScriptRoot '..\Cleave.exe')
)

$ErrorActionPreference = 'Stop'
$start = [System.Diagnostics.ProcessStartInfo]::new()
$start.FileName = (Get-Item -LiteralPath $Executable).FullName
$start.CreateNoWindow = $true
$start.UseShellExecute = $false
$start.RedirectStandardInput = $true
$start.RedirectStandardOutput = $true
$start.StandardInputEncoding = [System.Text.UTF8Encoding]::new($false)
$start.StandardOutputEncoding = [System.Text.UTF8Encoding]::new($false)
$start.ArgumentList.Add('--agent')
foreach ($file in $Inputs) {
    $start.ArgumentList.Add('--input')
    $start.ArgumentList.Add((Get-Item -LiteralPath $file).FullName)
}
if ($OutputDirectory) {
    $start.ArgumentList.Add('--output-dir')
    $start.ArgumentList.Add((Get-Item -LiteralPath $OutputDirectory).FullName)
}
if ($OutputFile) {
    $start.ArgumentList.Add('--output')
    $start.ArgumentList.Add($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputFile))
}
if ($ProjectId) {
    $start.ArgumentList.Add('--project-id')
    $start.ArgumentList.Add($ProjectId)
}
if ($Library) { $start.ArgumentList.Add('--library') }

$lines = Get-Content -LiteralPath $Requests -Encoding utf8
$process = [System.Diagnostics.Process]::Start($start)
try {
    foreach ($line in $lines) {
        if ([string]::IsNullOrWhiteSpace($line)) { continue }
        $request = $line | ConvertFrom-Json
        $process.StandardInput.WriteLine($line)
        $process.StandardInput.Flush()
        $raw = $process.StandardOutput.ReadLine()
        if ($null -eq $raw) { throw "Cleave cerró la sesión durante $($request.op)" }
        $reply = $raw | ConvertFrom-Json
        Write-Output $raw
        if ($reply.error) { throw "$($request.op) [$($reply.code)] $($reply.error)" }
        if ($reply.result.state -in 'error','cancelled') { throw $reply.result.message }
        if ($request.op -eq 'export.verify' -and !$reply.result.ok) { throw 'Revisá el informe de verificación' }
    }
    $process.StandardInput.Close()
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) { throw "Cleave finalizó con código $($process.ExitCode)" }
} finally {
    $process.StandardInput.Close()
    $process.Dispose()
}
