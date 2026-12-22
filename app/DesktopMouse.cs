using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using System.Windows.Forms;
using Accessibility;
using Microsoft.Web.WebView2.WinForms;

namespace Minazuki
{
    // Explorer always owns the real desktop. Only mirror pointer, wheel and primary-button input
    // into this page's WebView, never activate a window or consume a click.
    internal sealed class DesktopMouse : IDisposable
    {
        [StructLayout(LayoutKind.Sequential)]
        struct Device { public ushort page,usage; public uint flags; public IntPtr target; }
        [StructLayout(LayoutKind.Sequential)]
        struct Header { public uint type,size; public IntPtr device,param; }
        [StructLayout(LayoutKind.Sequential)]
        struct MouseData {
            public Header header;
            public ushort flags,padding,buttons,data;
            public uint rawButtons;
            public int deltaX,deltaY;
            public uint extra;
        }
        [DllImport("user32.dll")] static extern bool RegisterRawInputDevices(ref Device device,uint count,uint size);
        [DllImport("user32.dll")] static extern uint GetRawInputData(IntPtr handle,uint command,out MouseData input,ref uint size,uint headerSize);
        [DllImport("user32.dll")] static extern bool GetCursorPos(out Point point);
        [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
        [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point point);
        [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr window);
        [DllImport("oleacc.dll")]
        static extern int AccessibleObjectFromWindow(IntPtr hwnd,uint objectId,ref Guid iid,out IAccessible element);

        const uint InputSink=0x100,Remove=1,ReadInput=0x10000003;
        static readonly uint DeviceSize=(uint)Marshal.SizeOf(typeof(Device));
        static readonly uint HeaderSize=(uint)Marshal.SizeOf(typeof(Header));
        static readonly uint MouseSize=(uint)Marshal.SizeOf(typeof(MouseData));
        readonly Desktop desktop;
        readonly WebView2 web;
        readonly MouseRoute route;
        readonly Timer timer=new Timer{Interval=15};
        string target="";
        bool registered,swapped,disposed,logged,haveSample,lastDown;
        Point lastPosition;

        public DesktopMouse(Desktop host,WebView2 view){
            desktop=host;web=view;
            route=new MouseRoute(Dispatch,ex=>{
                if(!disposed&&!logged){Log.Add("Wallpaper mouse: "+ex.Message);logged=true;}
            });
            timer.Tick+=(s,e)=>Sample(PrimaryDown());
        }
        async Task Dispatch(string json){
            if(!disposed&&!web.IsDisposed&&web.CoreWebView2!=null)
                await web.CoreWebView2.CallDevToolsProtocolMethodAsync("Input.dispatchMouseEvent",json);
        }
        bool PrimaryDown(){return (GetAsyncKeyState(swapped?2:1)&0x8000)!=0;}

        public void SetTarget(string id){
            if(disposed||target==id)return;
            timer.Stop();
            if(registered){
                desktop.RawMouse-=OnPacket;
                var remove=new Device{page=1,usage=2,flags=Remove};
                RegisterRawInputDevices(ref remove,1,DeviceSize);
                registered=false;
            }
            target=id;haveSample=false;
            swapped=SystemInformation.MouseButtonsSwapped;
            lastDown=id!=""&&PrimaryDown();
            route.Reset(lastDown);
            if(id=="")return;
            // Mouse only. No capture, suppression of legacy events or keyboard.
            var mouse=new Device{page=1,usage=2,flags=InputSink,target=desktop.Handle};
            registered=RegisterRawInputDevices(ref mouse,1,DeviceSize);
            if(registered)desktop.RawMouse+=OnPacket;
            else Log.Add("Using sampled desktop mouse input.");
            timer.Start();
        }
        void OnPacket(IntPtr handle){
            // Preserve a fast down/up pair even if both fall between ticks.
            MouseData raw;uint bytes=MouseSize;
            if(GetRawInputData(handle,ReadInput,out raw,ref bytes,HeaderSize)!=MouseSize||raw.header.type!=0)return;
            if((raw.buttons&(swapped?4:1))!=0)Sample(true);
            if((raw.buttons&(swapped?8:2))!=0)Sample(false);
            if((raw.buttons&0x0400)!=0)Sample(PrimaryDown(),-unchecked((short)raw.data));
        }
        static bool EmptyListSpace(IntPtr list,Point p){
            // The desktop list returns CHILDID_SELF on empty space. Reject
            // individual icons, other objects and failed hit tests.
            const uint Client=0xfffffffc;
            Guid iid=typeof(IAccessible).GUID;
            IAccessible items=null;
            try{
                if(AccessibleObjectFromWindow(list,Client,ref iid,out items)!=0||items==null)return false;
                object hit=items.accHitTest(p.X,p.Y);
                return hit is int&&(int)hit==0;
            }catch(COMException){return false;}
            finally{if(items!=null&&Marshal.IsComObject(items))Marshal.ReleaseComObject(items);}
        }

        void Sample(bool down,int wheel=0){
            if(disposed||target==""||web.IsDisposed||!web.IsHandleCreated)return;
            Point screen;
            if(!GetCursorPos(out screen)){haveSample=false;route.Sample(false,down,0,0,1);return;}
            if(wheel==0&&haveSample&&lastDown==down&&lastPosition==screen)return;
            bool edge=lastDown!=down;
            haveSample=true;lastPosition=screen;lastDown=down;
            Point local=web.PointToClient(screen);
            bool over=web.ClientRectangle.Contains(local);
            if(over){
                IntPtr hit=WindowFromPoint(screen);
                bool list;
                over=desktop.IsShellSurface(hit,out list);
                // Hit test both ends of a click, not every high-rate mouse move.
                if(over&&list&&(edge||wheel!=0))over=EmptyListSpace(hit,screen);
            }
            if(disposed||target==""||web.IsDisposed)return;
            if(!over){route.Sample(false,down,0,0,1);return;}
            double dpi=GetDpiForWindow(web.Handle);
            route.Sample(true,down,local.X,local.Y,(dpi>0?dpi/96.0:1)*web.ZoomFactor,wheel);
        }
        public void Dispose(){
            if(disposed)return;
            SetTarget("");
            disposed=true;
            timer.Dispose();
        }
    }
}
