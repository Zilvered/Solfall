# Embedded in the launcher. Only the Send button can start an HTTP request.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Net.Http
[System.Windows.Forms.Application]::EnableVisualStyles()
[Console]::InputEncoding = [Text.UTF8Encoding]::new($false)
$payload = [Console]::In.ReadToEnd()
$report = $payload | ConvertFrom-Json
$form = New-Object Windows.Forms.Form
$form.Text = 'Solfall Benchmark v3   /   Results saved'
$form.StartPosition = 'CenterScreen'
$form.Width = 650
$form.Height = [Math]::Min(720,[Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Height)
$form.MinimumSize = [Drawing.Size]::new(420,400)
$form.Font = [Drawing.Font]::new('Segoe UI',10)
$intro = New-Object Windows.Forms.Label
$intro.Dock = 'Top'
$intro.Height = 142
$intro.Padding = [Windows.Forms.Padding]::new(12)
$intro.Text = 'Send the report below to the Solfall developer via ChatGPT Sites to improve performance? Only the developer can view the hosted results. Reports expire after 90 days and are removed on the next submission or dashboard refresh. No saves, file paths or account details are sent. Your local copy stays in Results.'
$preview = New-Object Windows.Forms.TextBox
$preview.Multiline = $true
$preview.ReadOnly = $true
$preview.ScrollBars = 'Vertical'
$preview.Dock = 'Fill'
$preview.Text = $payload.Replace("`n","`r`n")
$buttons = New-Object Windows.Forms.FlowLayoutPanel
$buttons.Dock = 'Bottom'
$buttons.Height = 60
$buttons.Padding = [Windows.Forms.Padding]::new(6)
$keep = New-Object Windows.Forms.Button
$keep.Text = 'Keep private'
$keep.DialogResult = 'Cancel'
$send = New-Object Windows.Forms.Button
$send.Text = 'Send results'
$send.DialogResult = 'Yes'
foreach ($b in $keep,$send) {
    $b.Width = 160
    $b.Height = 38
    $buttons.Controls.Add($b)
}
$form.Controls.AddRange([Windows.Forms.Control[]]@($preview,$intro,$buttons))
$form.AcceptButton = $keep
$form.CancelButton = $keep
$form.ActiveControl = $keep
while ($form.ShowDialog() -eq 'Yes') {
    $handler = New-Object Net.Http.HttpClientHandler
    $handler.AllowAutoRedirect = $false
    $client = [Net.Http.HttpClient]::new($handler)
    $client.Timeout = [TimeSpan]::FromSeconds(12)
    $client.MaxResponseContentBufferSize = 4096
    $client.DefaultRequestHeaders.Add('X-Solfall-Consent','send-v3')
    $content = [Net.Http.StringContent]::new($payload,[Text.Encoding]::UTF8,'application/json')
    try {
        $response = $client.PostAsync('https://solfall-powered-lines.largebrine64.chatgpt.site/v3/reports',$content).GetAwaiter().GetResult()
        $null = $response.EnsureSuccessStatusCode()
        $reply = $response.Content.ReadAsStringAsync().GetAwaiter().GetResult() | ConvertFrom-Json
        if ($reply.accepted -cne $report.id) { throw 'Missing receipt' }
        [void][Windows.Forms.MessageBox]::Show('Results received. Thank you for testing Solfall!','Solfall Benchmark')
        break
    } catch {
        $intro.Text = 'Delivery could not be confirmed. Your report is still saved locally. Retry the same report to avoid a duplicate, or close to finish without another attempt.'
        $keep.Text = 'Close'
        $send.Text = 'Retry'
    } finally {
        $content.Dispose()
        $client.Dispose()
    }
}
$form.Dispose()
