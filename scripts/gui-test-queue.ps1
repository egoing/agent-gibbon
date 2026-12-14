# Forward all queue commands from the owning worktree, including quoted evidence.
$ErrorActionPreference = 'Stop'
$queue = Join-Path $PSScriptRoot 'gui-test-queue.py'
$queueArgs = $args
if ($queueArgs.Count -eq 0) {
    $queueArgs = @('status')
}

Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    foreach ($name in 'py', 'python', 'python3') {
        $launcher = Get-Command $name -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if (!$launcher) { continue }
        $options = @()
        if ($name -eq 'py') { $options = @('-3') }
        & $launcher.Source @options -c 'import sys, sqlite3, tkinter; sys.exit(sys.version_info < (3, 11))'
        if ($LASTEXITCODE -ne 0) { continue }
        & $launcher.Source @options $queue @queueArgs
        exit $LASTEXITCODE
    }
    throw 'Install Python 3.11 or newer with SQLite and Tcl/Tk.'
}
finally {
    Pop-Location
}
