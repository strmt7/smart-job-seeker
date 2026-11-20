param([string]$Model)
$ErrorActionPreference='Stop'
if ($env:OS -ne 'Windows_NT') { throw 'This evaluation runner requires Windows resource counters.' }
$repo=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$fixtureDir=Join-Path $repo 'apps/web_app/tests'
$cases=@(Get-Content -LiteralPath (Join-Path $fixtureDir 'local-model-eval-cases.json') -Raw | ConvertFrom-Json)
if($cases.Count -ne 11){throw 'Evaluation fixture count does not match the grader.'}
$loaded=@((Invoke-RestMethod 'http://127.0.0.1:11434/api/ps' -TimeoutSec 5).models)
if($loaded.Count -ne 1 -or -not $loaded[0].name){throw 'Start exactly one local model before running this evaluation.'}
if([string]::IsNullOrWhiteSpace($Model)){$Model=$loaded[0].name}
$tags=Invoke-RestMethod 'http://127.0.0.1:11434/api/tags' -TimeoutSec 5
$matching=@($tags.models|Where-Object {$_.name -ceq $Model -and -not $_.remote_model -and -not $_.remote_host})
if($matching.Count -ne 1 -or $loaded[0].digest -cne $matching[0].digest -or $loaded[0].name -cne $Model){
 throw 'The selected installed model must match the model already running locally.'
}
$details=Invoke-RestMethod 'http://127.0.0.1:11434/api/show' -Method Post -ContentType 'application/json' -Body (@{model=$Model}|ConvertTo-Json -Compress) -TimeoutSec 5
$metadata=@{model=$Model;details=($details|Select-Object renderer,parser,capabilities,thinking)}|ConvertTo-Json -Depth 8 -Compress
$manifest=Join-Path $repo 'Cargo.toml'
$profileJson=$metadata | & cargo run --quiet --locked --manifest-path $manifest -p waypoint_inference --example model_evaluation_settings
if($LASTEXITCODE -ne 0){throw 'Cannot determine the model evaluation settings.'}
$generationSettings=$profileJson | ConvertFrom-Json
$context=[int]$generationSettings.context_length
function Resources {
 $os=Get-CimInstance Win32_OperatingSystem
 $gpu=(Get-Counter -Counter '\GPU Adapter Memory(*)\Dedicated Usage' -ErrorAction Stop).CounterSamples|Measure-Object -Property CookedValue -Maximum
 if($null -eq $gpu.Maximum){throw 'Dedicated GPU memory telemetry unavailable.'}
 return @{free_system_bytes=[long]$os.FreePhysicalMemory*1024;gpu_dedicated_bytes=[long]$gpu.Maximum}
}
function Resident {
 $status=Invoke-RestMethod 'http://127.0.0.1:11434/api/ps' -TimeoutSec 5
 $all=@($status.models)
 if($all.Count -ne 1 -or $all[0].name -cne $Model -or $all[0].digest -cne $matching[0].digest -or -not $all[0].size -or $all[0].size_vram -ne $all[0].size -or $all[0].context_length -ne $context){throw "The selected model must remain fully GPU-resident with a $context-token context."}
 return $all[0]
}
$initial=Resources
if($initial.free_system_bytes -lt 12GB){throw 'Evaluation requires at least 12 GiB of available system RAM.'}
$null=Resident
$outputDir=Join-Path $repo 'target/model-eval';New-Item -ItemType Directory -Force $outputDir|Out-Null
$path=Join-Path $outputDir ('evaluation-'+(Get-Date -Format 'yyyyMMdd-HHmmss')+'-'+[guid]::NewGuid().ToString('N')+'.jsonl')
function Save($value){$value|ConvertTo-Json -Depth 20 -Compress|Add-Content -LiteralPath $path -Encoding UTF8}
Save @{type='start';time=(Get-Date).ToUniversalTime().ToString('o');model=$Model;model_digest=$matching[0].digest;initial_resources=$initial;num_ctx=$context;thinking_requested=$generationSettings.think;keep_alive='30s';note='Fictional fixtures, local Ollama, sequential; no sites or application submissions.'}
foreach($case in $cases){
 try {
  $resources=Resources
  if($resources.free_system_bytes -lt 12GB){throw 'Available system RAM fell below 12 GiB.'}
  $null=Resident
  $options=$generationSettings.options.PSObject.Copy()
  $options.num_predict=[Math]::Max([int]$options.num_predict,[int]$case.num_predict)
  $options | Add-Member -NotePropertyName num_ctx -NotePropertyValue $context
  $request=@{model=$Model;prompt=$case.prompt;stream=$false;format='json';think=$generationSettings.think;keep_alive='30s';options=$options}
  if($case.image){if($case.image -notin @('fictional-form.png','fictional-dense-form.png')){throw 'Invalid fixture image.'};$request.images=@([Convert]::ToBase64String([IO.File]::ReadAllBytes((Join-Path $fixtureDir $case.image))))}
  $timer=[Diagnostics.Stopwatch]::StartNew()
  $response=Invoke-RestMethod 'http://127.0.0.1:11434/api/generate' -Method Post -ContentType 'application/json' -Body ([Text.Encoding]::UTF8.GetBytes(($request|ConvertTo-Json -Depth 8 -Compress))) -TimeoutSec 120
  $timer.Stop();$resident=Resident
  $returnedThinking=-not [string]::IsNullOrWhiteSpace($response.thinking) -or $response.response -match '(?s)<think>\s*\S.*?</think>'
  Save @{type='case';name=$case.name;prompt=$case.prompt;raw_response=$response.response;done=$response.done;done_reason=$response.done_reason;elapsed_ms=$timer.ElapsedMilliseconds;resources=(Resources);resident=@($resident);image=$case.image;thinking_requested=$generationSettings.think;thinking_returned=$returnedThinking;generation_token_limit=$options.num_predict}
 } catch {Save @{type='error';name=$case.name;error=$_.Exception.Message;time=(Get-Date).ToUniversalTime().ToString('o')};throw "Evaluation stopped at $($case.name); partial receipt: $path. $($_.Exception.Message)"}
}
Write-Output $path
