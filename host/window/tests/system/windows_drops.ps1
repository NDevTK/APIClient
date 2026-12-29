# A window whose program has all this dragged from it, and a pointer that takes it to the point of the screen that it is given and lets go there.
# Says that its window is shown, and what became of it.
param([int]$x, [int]$y)
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System;
using System.Drawing;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;

public class Source : Form {
    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint what, int x, int y, uint data, IntPtr extra);
    const uint MOVE = 1, DOWN = 2, UP = 4;
    readonly Point to;

    Source(Point to) {
        this.to = to;
        StartPosition = FormStartPosition.Manual;
        FormBorderStyle = FormBorderStyle.None;
        TopMost = true;
        Bounds = new Rectangle(to.X + 500, to.Y, 100, 100);
    }

    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern bool GetCursorPos(out Point p);
    static void Says(string what) {
        Point p; GetCursorPos(out p); StringBuilder s = new StringBuilder(100); IntPtr w = WindowFromPoint(p); GetWindowText(w, s, 100);
        Console.Error.WriteLine("DBG " + what + " at " + p + " over " + w + " '" + s + "' foreground");
    }
    protected override void OnGiveFeedback(GiveFeedbackEventArgs e) { Says("feedback " + e.Effect); base.OnGiveFeedback(e); }
    protected override void OnQueryContinueDrag(QueryContinueDragEventArgs e) { Says("query " + e.KeyState + " " + e.Action); base.OnQueryContinueDrag(e); }
    static void Goes(int x, int y) {
        SetCursorPos(x, y);
        mouse_event(MOVE, 1, 0, 0, IntPtr.Zero);
        Thread.Sleep(100);
    }

    protected override void OnShown(EventArgs e) {
        Console.WriteLine("shown");
        Point from = new Point(Left + 50, Top + 50);
        Thread hand = new Thread(() => {
            Thread.Sleep(500);
            Goes(from.X, from.Y);
            Says("to press");
            mouse_event(DOWN, 0, 0, 0, IntPtr.Zero);
            Thread.Sleep(500);
            for (int at = 1; at <= 10; at++)
                Goes(from.X + (to.X - from.X) * at / 10, from.Y + (to.Y - from.Y) * at / 10);
            for (int at = 1; at <= 10; at++)
                Goes(to.X + at, to.Y);
            Says("to let go");
            mouse_event(UP, 0, 0, 0, IntPtr.Zero);
        });
        hand.IsBackground = true;
        hand.Start();
    }

    static string Html(string part) {
        string lines = "Version:0.9\r\nStartHTML:{0:D8}\r\nEndHTML:{1:D8}\r\nStartFragment:{2:D8}\r\nEndFragment:{3:D8}\r\n";
        string head = "<html><body><!--StartFragment-->", tail = "<!--EndFragment--></body></html>";
        int start = string.Format(lines, 0, 0, 0, 0).Length, from = start + head.Length, end = from + part.Length;
        return string.Format(lines, start, end + tail.Length, from, end) + head + part + tail;
    }

    protected override void OnMouseDown(MouseEventArgs e) {
        Says("pressed");
        DataObject data = new DataObject();
        data.SetData(DataFormats.UnicodeText, "\u00e9");
        data.SetData(DataFormats.Html, Html("<b>x</b>"));
        data.SetData("UniformResourceLocatorW", new MemoryStream(Encoding.Unicode.GetBytes("https://a.test/\0")));
        data.SetData(DataFormats.FileDrop, new string[] { "C:\\a b", "C:\\c" });
        Console.WriteLine(DoDragDrop(data, DragDropEffects.Copy | DragDropEffects.Link));
        Close();
    }

    public static void Drags(int x, int y) {
        SetProcessDPIAware();
        // An error ends the program and is no box that waits for somebody.
        Application.SetUnhandledExceptionMode(UnhandledExceptionMode.ThrowException);
        Application.Run(new Source(new Point(x, y)));
    }
}
'@
[Source]::Drags($x, $y)
