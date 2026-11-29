<#
.SYNOPSIS
  Gets the thing.
#>
# A line comment.
function GetThing {
  param(
    [Parameter(Mandatory)] [string]$Name,
    $Other
  )
  $result = Get-Item -Path $Name
  Write-Output $result
}
class Widget : Base {
  [string]$Label
}
$count = 3
Write-Output 'A plain message here'
