# A window that takes what is dropped on it for a copy, and a pointer that drags from the point of the screen that it is given: once to that window, and once
# there and back. Says that its window is shown, and what fell.
param([int]$x, [int]$y)
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System;
using System.Drawing;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;

public class Target : Form {
    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint what, int x, int y, uint data, IntPtr extra);
    const uint MOVE = 1, DOWN = 2, UP = 4;
    readonly Point from;

    Target(Point from) {
        this.from = from;
        StartPosition = FormStartPosition.Manual;
        FormBorderStyle = FormBorderStyle.None;
        TopMost = true;
        AllowDrop = true;
        Bounds = new Rectangle(from.X + 500, from.Y, 100, 100);
    }

    static void Goes(int x, int y) {
        SetCursorPos(x, y);
        mouse_event(MOVE, 1, 0, 0, IntPtr.Zero);
        Thread.Sleep(100);
    }

    static void Goes(Point a, Point b) {
        for (int at = 1; at <= 10; at++)
            Goes(a.X + (b.X - a.X) * at / 10, a.Y + (b.Y - a.Y) * at / 10);
        Thread.Sleep(500);
    }

    protected override void OnShown(EventArgs e) {
        Console.WriteLine("shown");
        Point to = new Point(Left + 50, Top + 50);
        Thread hand = new Thread(() => {
            Thread.Sleep(500);
            foreach (bool back in new bool[] { false, true }) {
                Goes(from.X, from.Y);
                mouse_event(DOWN, 0, 0, 0, IntPtr.Zero);
                // The shell of that window has something dragged by now.
                Thread.Sleep(1000);
                Goes(from, to);
                if (back) Goes(to, from);
                mouse_event(UP, 0, 0, 0, IntPtr.Zero);
                Thread.Sleep(1000);
            }
            BeginInvoke((MethodInvoker)Close);
        });
        hand.IsBackground = true;
        hand.Start();
    }

    protected override void OnDragEnter(DragEventArgs e) {
        e.Effect = DragDropEffects.Copy;
    }

    protected override void OnDragDrop(DragEventArgs e) {
        string text = (string)e.Data.GetData(DataFormats.UnicodeText);
        string html = (string)e.Data.GetData(DataFormats.Html);
        MemoryStream link = (MemoryStream)e.Data.GetData("UniformResourceLocatorW");
        string address = Encoding.Unicode.GetString(link.ToArray()).Split('\0')[0];
        Console.WriteLine("{0:x} {1} {2}", (int)text[0], html.Contains("<b>x</b>"), address);
    }

    public static void Takes(int x, int y) {
        SetProcessDPIAware();
        // An error ends the program and is no box that waits for somebody.
        Application.SetUnhandledExceptionMode(UnhandledExceptionMode.ThrowException);
        Application.Run(new Target(new Point(x, y)));
    }
}
'@
[Target]::Takes($x, $y)
