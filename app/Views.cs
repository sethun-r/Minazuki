using System;
using System.Drawing;
using System.IO;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows.Forms;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;

namespace Minazuki
{
    public sealed class Command
    {
        public string type="", key="", value="", message="";
    }
    internal sealed class Page : IDisposable
    {
        readonly WebView2 web;
        readonly DesktopMouse mouse;
        readonly string url;
        readonly Action<string> failed;
        readonly Action<Command> receive;
        bool dead;
        public bool Ready {get;private set;}
        public Page(Control parent,bool panel,Action<Command> messages,Action<string> failure){
            web=new WebView2{Dock=DockStyle.Fill,TabStop=panel,AllowExternalDrop=false,
               DefaultBackgroundColor=panel?Color.FromArgb(18,18,21):Color.Black};
            parent.Controls.Add(web);
            if(!panel)mouse=new DesktopMouse((Desktop)parent,web);
            url="https://minazuki.example/"+(panel?"ui":"wallpaper")+"/index.html";
            receive=messages;failed=failure;
        }
        public async Task Open(CoreWebView2Environment env,WallStore store,MusicFeed music){
            try{
                await web.EnsureCoreWebView2Async(env);
                if(dead||web.IsDisposed)return;
                var core=web.CoreWebView2;
                core.SetVirtualHostNameToFolderMapping("minazuki.example",Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"web"),CoreWebView2HostResourceAccessKind.Deny);
                core.Settings.AreDevToolsEnabled=false;
                core.Settings.AreDefaultContextMenusEnabled=false;
                core.Settings.AreDefaultScriptDialogsEnabled=false;
                core.Settings.AreHostObjectsAllowed=false;
                core.Settings.IsStatusBarEnabled=false;
                core.Settings.IsZoomControlEnabled=false;
                core.Settings.AreBrowserAcceleratorKeysEnabled=false;
                core.Settings.IsWebMessageEnabled=true;
                core.NewWindowRequested+=(s,e)=>e.Handled=true;
                core.PermissionRequested+=(s,e)=>e.State=CoreWebView2PermissionState.Deny;
                core.DownloadStarting+=(s,e)=>e.Cancel=true;
                core.NavigationStarting+=(s,e)=>{
                    if(e.Uri!=url)e.Cancel=true;
                    else {Ready=false;SetMouseTarget("");}
                };
                core.NavigationCompleted+=(s,e)=>{
                    if(!dead&&!e.IsSuccess)failed("Local page failed to load ("+e.WebErrorStatus+").");
                };
                core.ProcessFailed+=(s,e)=>{
                    if(dead)return;
                    if(e.ProcessFailedKind==CoreWebView2ProcessFailedKind.BrowserProcessExited ||
                       e.ProcessFailedKind==CoreWebView2ProcessFailedKind.RenderProcessExited){
                        Ready=false;SetMouseTarget("");
                        failed("WebView2 stopped. Restart the wallpaper from the tray.");
                    }
                };
                core.WebMessageReceived+=(s,e)=>{
                    if(dead || e.Source!=url)return;
                    try{
                        string json=e.WebMessageAsJson;
                        if(json.Length>4096)return;
                        var cmd=new JavaScriptSerializer().Deserialize<Command>(json);
                        if(cmd==null)return;
                        if(cmd.type=="ready")Ready=true;
                        receive(cmd);
                    }catch(Exception ex){Log.Add(ex.Message);}
                };
                MediaServer.Attach(core,env,store,music);
                var pauseScript=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"web","wallpaper","js","web-pause.js");
                await core.AddScriptToExecuteOnDocumentCreatedAsync(File.ReadAllText(pauseScript));
                if(!dead&&!web.IsDisposed)core.Navigate(url);
            }catch(Exception ex){if(!dead)failed(ex.Message);}
        }
        public void Send(string json){
            if(!Ready||dead||web.IsDisposed)return;
            try{web.CoreWebView2.PostWebMessageAsJson(json);}
            catch(Exception ex){Log.Add(ex.Message);}
        }
        public void SetMouseTarget(string id){if(mouse!=null)mouse.SetTarget(id);}
        public void Dispose(){dead=true;Ready=false;if(mouse!=null)mouse.Dispose();web.Dispose();}
    }

    internal sealed class SettingsWindow : Form
    {
        public SettingsWindow(Icon icon){
            Text="Minazuki  ·  Wallpaper settings";Icon=icon;
            StartPosition=FormStartPosition.CenterScreen;BackColor=Color.FromArgb(18,18,21);
            AutoScaleMode=AutoScaleMode.None;
            Size available=Screen.PrimaryScreen.WorkingArea.Size;
            double scale;
            using(var g=Graphics.FromHwnd(IntPtr.Zero)){scale=Math.Max(1.0,g.DpiX/96.0);}
            MinimumSize=new Size(Math.Min(available.Width, (int)(620*scale)),Math.Min(available.Height,(int)(475*scale)));
            ClientSize=new Size(Math.Min((int)(1020*scale),available.Width-48),Math.Min((int)(770*scale),available.Height-90));
        }
    }
}
