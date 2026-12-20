using System.Windows.Forms;
using Microsoft.Web.WebView2.WinForms;
class P { [System.STAThread] static void Main() {
var form = new Form { Text = "fixture-wv2", Width = 432, Height = 378 };
var wv = new WebView2 { Dock = DockStyle.Fill };
form.Controls.Add(wv);
wv.CoreWebView2InitializationCompleted += (_, e) => {
  if (!e.IsSuccess) { form.Text = "init-failed"; return; }
  wv.CoreWebView2.DocumentTitleChanged += (_, _) => form.Text = wv.CoreWebView2.DocumentTitle;
  wv.NavigateToString("<html><title>fixture-wv2</title><body style='background:#2a7fd4'><button style='font-size:20px;padding:10px' onclick=\"document.title='clicked:'+(window.n=(window.n||0)+1)\">Click me</button></body></html>");
};
form.Load += async (_, _) => { await wv.EnsureCoreWebView2Async(null); };
Application.Run(form);

} }
