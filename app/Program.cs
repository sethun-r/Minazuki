using System;
using System.IO;
using System.Windows.Forms;
using System.Threading;
using System.Reflection;
using Microsoft.Win32;

[assembly:System.Runtime.Versioning.TargetFramework(".NETFramework,Version=v4.8")]
[assembly:AssemblyTitle("Minazuki")]
[assembly:AssemblyProduct("Minazuki Live Wallpaper")]
[assembly:AssemblyVersion("1.2.0.0")]
[assembly:AssemblyFileVersion("1.2.0.0")]

namespace Minazuki
{
    static class Log
    {
        public static readonly string Folder=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Minazuki");
        public static void Add(string message){
            try{
                string path=Path.Combine(Folder,"app.log");
                if(File.Exists(path)&&new FileInfo(path).Length>100000)File.Delete(path);
                File.AppendAllText(path,DateTime.Now.ToString("s")+"  "+message+Environment.NewLine);
            }catch(Exception){}
        }
    }
    static class Startup
    {
        const string Key=@"Software\Microsoft\Windows\CurrentVersion\Run";
        public static bool Enabled{
            get{
                try{using(var k=Registry.CurrentUser.OpenSubKey(Key))return k!=null&&k.GetValue("Minazuki")!=null;}
                catch(Exception){return false;}
            }
            set{
                using(var key=Registry.CurrentUser.CreateSubKey(Key)){
                    if(value)key.SetValue("Minazuki","\""+Application.ExecutablePath+"\" --startup");
                    else key.DeleteValue("Minazuki",false);
                }
            }
        }
    }

    internal static class Program
    {
        const string AppId=@"Local\Minazuki.T4X.96F712A2";
        [STAThread]
        static int Main(string[] args){
            bool quiet=Array.IndexOf(args,"--startup")>=0;
            bool end=Array.IndexOf(args,"--exit")>=0;
            bool fresh;
            using(var open=new EventWaitHandle(false,EventResetMode.AutoReset,AppId+".Open"))
            using(var stop=new EventWaitHandle(false,EventResetMode.AutoReset,AppId+".Exit"))
            using(var instance=new Mutex(true,AppId,out fresh)){
                if(!fresh){
                    if(end){
                        stop.Set();
                        try{if(!instance.WaitOne(7500))return 1;instance.ReleaseMutex();}
                        catch(AbandonedMutexException){}
                    }else if(!quiet)open.Set();
                    return 0;
                }
                try{
                    if(end)return 0;
                    Directory.CreateDirectory(Log.Folder);
                    Application.EnableVisualStyles();
                    Application.SetCompatibleTextRenderingDefault(false);
                    Application.ThreadException+=(s,e)=>Log.Add(e.Exception.ToString());
                    using(var host=new Controller(open,stop,quiet))Application.Run(host);
                    return 0;
                }catch(Exception ex){
                    Log.Add(ex.ToString());
                    if(!quiet)MessageBox.Show(ex.Message,"Minazuki",MessageBoxButtons.OK,MessageBoxIcon.Error);
                    return 1;
                }finally{instance.ReleaseMutex();}
            }
        }
    }
}
