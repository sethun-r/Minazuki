using System;
using System.IO;
using System.Drawing;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;
using System.Web.Script.Serialization;
using Microsoft.Web.WebView2.Core;
using Timer=System.Windows.Forms.Timer;

namespace Minazuki
{
    internal sealed class Controller : ApplicationContext
    {
        readonly EventWaitHandle open,stop;
        readonly Timer tick=new Timer{Interval=100};
        readonly Timer save=new Timer{Interval=350};
        readonly string path=Path.Combine(Log.Folder,"settings.json");
        readonly WallStore store=new WallStore(Path.Combine(Log.Folder,"Wallpapers"));
        readonly MusicFeed music=new MusicFeed();
        string previewMusic="";
        readonly PowerReader power=new PowerReader();
        readonly JavaScriptSerializer json=new JavaScriptSerializer();
        readonly NotifyIcon tray;
        readonly Icon icon;
        readonly ContextMenuStrip menu=new ContextMenuStrip();
        readonly ToolStripMenuItem summary=new ToolStripMenuItem("Checking power mode"), pause=new ToolStripMenuItem("Pause wallpaper");
        readonly Options options;
        Reading reading=new Reading();
        Profile mode;
        bool importing;
        string recent="",lastErrorId="",lastChecked="",readyPaper="";
        bool missing;
        int importNumber;
        Profile lastMode=Profile.Silent;
        bool quitting,starting,initial=true,wantsWindow,red,paused,full,startup,attaching,rebuild;
        string source="Checking",notice="",desktopState="Connecting",lastScene="",lastStatus="";
        string saveState="Saved";
        DateTime retry,attachedAt;
        SettingsWindow window;
        Page ui,scene;
        Desktop desktop;
        CoreWebView2Environment environment;
        public Controller(EventWaitHandle show,EventWaitHandle close,bool quiet){
            open=show;stop=close;wantsWindow=!quiet;
            options=Options.Load(path);startup=Startup.Enabled;
            foreach(var item in options.papers)store.Identify(item);
            icon=Icon.ExtractAssociatedIcon(Application.ExecutablePath)??SystemIcons.Application;
            summary.Enabled=false;
            menu.Items.Add(summary);
            menu.Items.Add("Wallpaper settings",null,(s,e)=>ShowSettings());
            menu.Items.Add(pause);
            pause.Click+=(s,e)=>TogglePause();
            menu.Items.Add("Restart wallpaper",null,(s,e)=>Reattach());
            menu.Items.Add(new ToolStripSeparator());
            menu.Items.Add("Exit Minazuki",null,(s,e)=>Quit());
            tray=new NotifyIcon{Icon=icon,Text="Minazuki",ContextMenuStrip=menu,Visible=true};
            tray.MouseClick+=(s,e)=>{if(e.Button==MouseButtons.Left)ShowSettings();};
            save.Tick+=(s,e)=>SaveNow();
            tick.Tick+=(s,e)=>OnTick();
            tick.Start();
        }
        async Task StartBrowser(){
            starting=true;
            try{
                // Explorer's transparent icon view can look opaque to the browser.
                // The host explicitly pauses rendering for full-screen apps.
                var webOptions=new CoreWebView2EnvironmentOptions("--disable-features=CalculateNativeWinOcclusion");
                environment=await CoreWebView2Environment.CreateAsync(null,Path.Combine(Log.Folder,"WebView2"),webOptions);
            }catch(Exception ex){
                Log.Add(ex.ToString());
                string hint="Minazuki needs Microsoft Edge WebView2 Runtime. You can repair or install the Evergreen Runtime from Microsoft.\n\n"+ex.Message;
                if(wantsWindow)MessageBox.Show(hint,"Minazuki",MessageBoxButtons.OK,MessageBoxIcon.Warning);
                else tray.ShowBalloonTip(5000,"Minazuki could not start","Check Microsoft Edge WebView2 Runtime.",ToolTipIcon.Warning);
                desktopState="WebView2 unavailable";wantsWindow=false;
                retry=DateTime.UtcNow.AddMinutes(2);
            }finally{starting=false;}
        }
        async void OnTick(){
            if(quitting)return;
            try{
                tick.Interval=500;
                if(stop.WaitOne(0)){Quit();return;}
                if(open.WaitOne(0))ShowSettings();
                reading=power.Read();
                full=options.pauseFull && Desktop.CoveredByFullscreen();
                if(initial){initial=false;retry=DateTime.MinValue;}
                if(environment==null&&!starting && DateTime.UtcNow>=retry)await StartBrowser();
                if(quitting)return;
                if(environment!=null){
                    if(wantsWindow)ShowSettings();
                    if(desktop!=null && !attaching && (rebuild||!desktop.RefreshPlacement(false)))DropDesktop();
                    if(desktop==null && !attaching && DateTime.UtcNow>=retry)AttachDesktop();
                    if(desktop!=null && desktopState=="Connecting" && (DateTime.UtcNow-attachedAt).TotalSeconds>20)
                        Failed("Wallpaper did not start. Try compatibility mode in Power sync.");
                }
                Refresh();
            }catch(Exception ex){Log.Add(ex.ToString());}
        }
        void Failed(string error){
            if(quitting)return;
            desktopState="Needs attention";notice=error;Log.Add(error);
            if(window==null)tray.ShowBalloonTip(4000,"Minazuki",error,ToolTipIcon.Warning);
            Refresh();
        }
        async void AttachDesktop(){
            attaching=true;rebuild=false;retry=DateTime.UtcNow.AddSeconds(4);
            try{
                desktop=Desktop.Attach(options.preferWorker);
                if(desktop==null){desktopState="Waiting for Explorer";return;}
                desktopState="Connecting";attachedAt=DateTime.UtcNow;
                scene=new Page(desktop,false,cmd=>{
                    if(cmd.type=="ready"){lastScene="";readyPaper="";Refresh();}
                    if(cmd.type=="painted"){desktopState="Running";Refresh();}
                    if(cmd.type=="error")Failed(cmd.message);
                    if(cmd.type=="mediaError" && cmd.key!=lastErrorId){
                        readyPaper="";
                        var bad=options.Find(cmd.key);
                        if(bad!=null){
                            lastErrorId=cmd.key;
                            notice="Could not play "+bad.name+". Showing Minazuki instead. Try H.264 MP4 or WebM.";
                            Log.Add(notice);Refresh();
                        }
                    }
                    if(cmd.type=="mediaReady"){lastErrorId="";readyPaper=cmd.key;music.Resend();Refresh();}
                },Failed);
                await scene.Open(environment,store,music);
            }catch(Exception ex){
                DropDesktop();Failed("Desktop connection failed. "+ex.Message);retry=DateTime.UtcNow.AddSeconds(10);
            }finally{attaching=false;}
        }
        void DropDesktop(){
            if(scene!=null){scene.Dispose();scene=null;}
            if(desktop!=null){desktop.Dispose();desktop=null;}
            lastScene="";readyPaper="";rebuild=false;
        }
        void Reattach(){
            notice="";rebuild=true;desktopState="Connecting";retry=DateTime.MinValue;
            Refresh();
        }
        async void ShowSettings(){
            if(quitting)return;
            if(environment==null){wantsWindow=true;retry=DateTime.MinValue;return;}
            wantsWindow=false;
            if(window!=null&&!window.IsDisposed){
                if(window.WindowState==FormWindowState.Minimized)window.WindowState=FormWindowState.Normal;
                window.Show();window.Activate();return;
            }
            startup=Startup.Enabled;
            window=new SettingsWindow(icon);
            window.FormClosed+=(s,e)=>{
                if(ui!=null)ui.Dispose();
                ui=null;window=null;lastStatus="";previewMusic="";
                Refresh();
                if(save.Enabled)SaveNow();
            };
            window.Show();window.Activate();
            ui=new Page(window,true,OnCommand,error=>{
                Log.Add(error);
                if(window!=null&&!quitting)window.BeginInvoke(new Action(()=>{
                    if(window!=null){MessageBox.Show(window,error,"Minazuki");if(window!=null)window.Close();}
                }));
            });
            await ui.Open(environment,store,music);
        }
        async void ChooseFiles(){
            if(window==null||quitting||importing)return;
            importing=true;
            try{
                using(var dialog=new OpenFileDialog()){
                    dialog.Title="Add live wallpapers";
                    dialog.Filter="Live wallpapers|*.mp4;*.m4v;*.webm;*.gif;*.webp;*.apng;*.png;*.jpg;*.jpeg;*.zip;*.html;*.htm;*.web|Videos|*.mp4;*.m4v;*.webm|Images and animations|*.gif;*.webp;*.apng;*.png;*.jpg;*.jpeg|Web projects and ZIPs|*.zip;*.html;*.htm;*.web";
                    dialog.CheckFileExists=true;dialog.Multiselect=true;dialog.RestoreDirectory=true;
                    if(dialog.ShowDialog(window)!=DialogResult.OK||quitting)return;
                    int added=0,failed=0;
                    string firstError="";
                    foreach(var f in dialog.FileNames){
                        if(quitting)break;
                        if(options.papers.Count>=500){failed++;firstError="Remove a wallpaper before adding more than 500.";break;}
                        notice="Importing "+Path.GetFileName(f)+"…";Refresh();
                        try{
                            var imported=await Task.Run(()=>store.Import(f));
                            if(quitting){store.Remove(imported.id);return;}
                            options.papers.Insert(0,imported);
                            recent=imported.id;importNumber++;added++;
                            SaveNow();
                        }catch(Exception ex){
                            failed++;
                            if(firstError=="")firstError=Path.GetFileName(f)+" — "+ex.Message;
                            Log.Add(ex.Message);
                        }
                    }
                    if(failed>0)notice=failed+" could not be imported. "+firstError;
                    else if(saveState!="Save failed")notice=added==1?"Added to your wallpapers. Choose where to use it.":added+" wallpapers added.";
                }
            }catch(Exception ex){notice=ex.Message;Log.Add(ex.ToString());}
            finally{importing=false;if(!quitting)Refresh();}
        }
        void RemovePaper(string id){
            var p=options.Find(id);
            if(p==null||quitting||window==null)return;
            if(MessageBox.Show(window,"Remove “"+p.name+"” from Minazuki? Your original file stays in place. Any mode using this copy will switch back to Minazuki.","Remove wallpaper",MessageBoxButtons.YesNo,MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)!=DialogResult.Yes)return;
            try{
                store.Remove(id);options.Forget(id);recent="";notice="Removed from your wallpapers.";SaveNow();
            }catch(Exception ex){notice="Unable to remove the copy. "+ex.Message;Refresh();}
        }
        void OnCommand(Command cmd){
            bool changed=false;
            switch(cmd.type){
                case "ready":
                    lastStatus="";previewMusic="";
                    Log.Add("Settings ready. Minazuki "+Application.ProductVersion);
                    break;
                case "musicPreview":previewMusic=cmd.key;music.Resend();break;
                case "import":
                    if(window!=null&&!importing)window.BeginInvoke(new Action(ChooseFiles));
                    return;
                case "remove":
                    if(window!=null)window.BeginInvoke(new Action(()=>RemovePaper(cmd.value)));
                    return;
                case "assign":
                    changed=options.Assign(cmd.key,cmd.value);
                    if(changed)notice="";
                    break;
                case "paper":
                    Paper paper=options.Find(cmd.message);
                    if(paper==null)return;
                    int number;
                    if(cmd.key=="rate" && int.TryParse(cmd.value,out number))paper.rate=number;
                    else if(cmd.key=="brightness" && int.TryParse(cmd.value,out number))paper.brightness=number;
                    else if(cmd.key=="fit")paper.fit=cmd.value;
                    else if(cmd.key=="colors")paper.colors=cmd.value=="true";
                    else if(cmd.key=="mouseInteraction")paper.mouseInteraction=cmd.value=="true";
                    else if(paper.Cosmo&&cmd.key=="music")paper.music=cmd.value=="true";
                    else if(paper.Cosmo&&cmd.key=="onlineLyrics")paper.onlineLyrics=cmd.value=="true";
                    else return;
                    changed=paper.Normalize();
                    break;
                case "slider":
                    int n;
                    if(int.TryParse(cmd.value,out n))changed=options.SetSlider(cmd.key,n);
                    break;
                case "toggle":
                    bool flag=cmd.value=="true";
                    if(cmd.key=="startup"){
                        try{Startup.Enabled=flag;startup=Startup.Enabled;notice="";}
                        catch(Exception){notice="Windows did not allow the startup change.";}
                    }else if(cmd.key=="neutral"){options.neutral=flag;changed=true;}
                    else if(cmd.key=="pauseFull"){options.pauseFull=flag;full=flag&&Desktop.CoveredByFullscreen();changed=true;}
                    else if(cmd.key=="preferWorker"){options.preferWorker=flag;changed=true;Reattach();}
                    break;
                case "select":
                    if(cmd.key=="source" && Options.ValidSource(cmd.value)){options.source=cmd.value;changed=true;}
                    if(cmd.key=="performance" && Options.ValidPerformance(cmd.value)){options.performance=cmd.value;changed=true;}
                    break;
                case "learn":
                    if(cmd.key!="silent"&&cmd.key!="turbo")return;
                    reading=power.Read();
                    notice=reading.Learn(options,cmd.key=="turbo");
                    changed=notice=="";
                    if(changed)notice=(cmd.key=="turbo"?"Turbo":"Silent")+" match saved.";
                    break;
                case "clear":options.silentKey=options.turboKey="";changed=true;notice="Saved matches cleared.";break;
                case "reset":options.ResetArt();changed=true;break;
                case "pause":TogglePause();return;
                case "restart":Reattach();return;
                case "dismiss":notice="";break;
                default:return;
            }
            if(changed){saveState="Saving";save.Stop();save.Start();}
            Refresh();
        }
        void TogglePause(){paused=!paused;Refresh();}
        void SaveNow(){
            save.Stop();
            try{options.Save(path);saveState="Saved";}
            catch(Exception ex){saveState="Save failed";notice="Could not save changes. "+ex.Message;Log.Add(ex.Message);}
            if(!quitting)Refresh();
        }
        void Refresh(){
            if(quitting)return;
            mode=reading.Detect(options,out source);
            red=Reading.IsRed(mode,options,red);
            if(mode!=Profile.Unknown)lastMode=mode;
            var active=options.Active(lastMode,red);
            string current=active==null?"":active.id;
            if(current!=lastChecked||rebuild){
                lastChecked=current;
                string mime;
                missing=active!=null&&store.Resolve(new Uri(active.Url),out mime)==null;
                if(missing)notice="The local copy of "+active.name+" is missing. Add the wallpaper again.";
            }
            if(missing)active=null;
            string style=active!=null && lastErrorId!=active.id?active.name:red?"Red":options.neutral?"Monochrome":"Original";
            if(style.Length>54)style=style.Substring(0,51)+"…";
            string label=mode==Profile.Unknown?"Unknown mode":mode.ToString();
            string status=desktopState=="Running"?(paused?"Paused":full?"Full screen":"Running"):desktopState;
            string title="Minazuki · "+label+" · "+status;
            if(tray.Text!=title)tray.Text=title;
            summary.Text=label+"  /  "+style.Replace("&","&&");
            pause.Text=paused?"Resume wallpaper":"Pause wallpaper";
            if(scene!=null&&scene.Ready){
                if(active==null)readyPaper="";
                scene.SetMouseTarget(MouseRoute.Target(active,readyPaper,paused||full||rebuild));
                string msg=json.Serialize(new {type="scene",paper=active,settings=options.sliders,neutral=options.neutral,red,paused=paused||full});
                if(msg!=lastScene){scene.Send(msg);lastScene=msg;}
            }
            bool running=active!=null&&active.id==readyPaper&&!paused&&!full&&!rebuild;
            bool visible=window!=null&&window.Visible&&window.WindowState!=FormWindowState.Minimized;
            music.SetTargets(running?active:null,scene,visible?options.Find(previewMusic):null,ui);
            if(ui!=null&&ui.Ready){
                string msg=json.Serialize(new {type="status",options,importing,importNumber,recent,activeId=active==null?"":active.id,red,paused,full,startup,source,notice,status,saveState,
                    mode=mode.ToString(),style,plan=reading.plan,planId=reading.planId,firmware=reading.asusInfo,overlay=reading.WindowsLabel,
                    layout=desktop==null?"Disconnected":desktop.LayoutName,canLearn=reading.Key!=""});
                if(msg!=lastStatus){ui.Send(msg);lastStatus=msg;}
            }
        }
        void Quit(){
            if(quitting)return;quitting=true;
            tick.Stop();
            if(save.Enabled)SaveNow();
            if(window!=null)window.Close();
            DropDesktop();
            tray.Visible=false;
            ExitThread();
        }
        protected override void Dispose(bool disposing){
            if(disposing){
                if(!quitting){quitting=true;if(save.Enabled)SaveNow();DropDesktop();}
                music.Dispose();tray.Dispose();menu.Dispose();tick.Dispose();save.Dispose();icon.Dispose();
            }
            base.Dispose(disposing);
        }
    }
}
