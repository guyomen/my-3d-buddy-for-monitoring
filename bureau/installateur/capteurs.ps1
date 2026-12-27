# Installe LibreHardwareMonitor, qui lit les capteurs, et le lance à chaque ouverture de Windows.
# L'installateur de la vigie exécute ce fichier en administrateur, si l'utilisateur a répondu oui (voir etapes.nsh).
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"    # la barre de progression ralentit beaucoup le téléchargement

# La version que la vigie sait lire. L'empreinte est celle publiée par winget.
$adresse = "https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases/download/v0.9.6/LibreHardwareMonitor.zip"
$empreinte = "086D9F1B5A99E643EDC2CFAAAC16051685B551E4C5AC0B32A57C58C0E529C001"

# Program Files : il tourne en administrateur, un autre programme ne doit pas pouvoir remplacer ses fichiers
$dossier = "$env:ProgramW6432\LibreHardwareMonitor"
if (Test-Path $dossier) { exit 1 }          # déjà installé à la main : ne rien écraser

try {
    New-Item -ItemType Directory $dossier | Out-Null
    $zip = "$dossier\telechargement.zip"
    Invoke-WebRequest $adresse -OutFile $zip -UseBasicParsing
    if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $empreinte) { throw "Fichier inattendu" }
    Expand-Archive $zip $dossier
    Remove-Item $zip

    # Options > Remote Web Server > Run, et Start Minimized
    Set-Content "$dossier\LibreHardwareMonitor.config" -Encoding UTF8 -Value @"
<?xml version="1.0" encoding="utf-8"?>
<configuration>
  <appSettings>
    <add key="runWebServerMenuItem" value="true" />
    <add key="startMinMenuItem" value="true" />
  </appSettings>
</configuration>
"@

    # Options > Run On Windows Startup : la même tâche que la sienne, la case sera cochée
    $tache = @{
        TaskName  = "LibreHardwareMonitor"
        Action    = New-ScheduledTaskAction -Execute "$dossier\LibreHardwareMonitor.exe" -WorkingDirectory $dossier
        Trigger   = New-ScheduledTaskTrigger -AtLogOn
        Principal = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType Interactive -RunLevel Highest
        Settings  = New-ScheduledTaskSettingsSet -StartWhenAvailable -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
            -DisallowHardTerminate -ExecutionTimeLimit ([TimeSpan]::Zero)
    }
    Register-ScheduledTask @tache | Out-Null
} catch {
    Remove-Item $dossier -Recurse -Force -ErrorAction SilentlyContinue    # pour pouvoir recommencer
    exit 1
}
Start-ScheduledTask "LibreHardwareMonitor"    # au premier lancement, il demande lui-même pour son pilote
