using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
class P { [STAThread] static void Main() {
var app = new Application();
var win = new Window { Title = "fixture-wpf", Width = 416, Height = 339 };
int n = 0;
var b = new Button { Content = "Click me", Width = 120, Height = 40, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(20) };
b.Click += (_, _) => win.Title = "clicked:" + (++n);
var grid = new Grid { Background = Brushes.Gold };
grid.Children.Add(b);
win.Content = grid;
var shot = Environment.GetEnvironmentVariable("BKS_SELFSHOT");
if (shot != null) win.ContentRendered += (_, _) => {
  var t = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
  t.Tick += (_, _) => { t.Stop();
    var rtb = new RenderTargetBitmap(400, 300, 96, 96, PixelFormats.Pbgra32); rtb.Render(grid);
    var px = new byte[4]; rtb.CopyPixels(new Int32Rect(300, 200, 1, 1), px, 4, 0);
    using var f = System.IO.File.Create(shot + ".png"); var enc = new PngBitmapEncoder(); enc.Frames.Add(BitmapFrame.Create(rtb)); enc.Save(f);
    System.IO.File.WriteAllText(shot, "wpf bgra at 300,200=" + string.Join(",", px)); };
  t.Start(); };
app.Run(win);
} }
