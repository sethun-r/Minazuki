using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Forms;

namespace Minazuki
{
    // The host is created as a child of Explorer. There is no top-level wallpaper
    // window to flash, obscure desktop icons, receive focus or appear in Alt+Tab.
    internal sealed class Desktop : Panel
    {
        [StructLayout(LayoutKind.Sequential)] struct BoundsRect{public int left,top,right,bottom;}
        [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindow(string cls,string title);
        [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string title);
        [DllImport("user32.dll")] static extern IntPtr SendMessageTimeout(IntPtr hwnd,uint msg,IntPtr wp,IntPtr lp,uint flags,uint ms,out IntPtr output);
        [DllImport("user32.dll")] static extern bool IsWindow(IntPtr hwnd);
        [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
        [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd,uint flags);
        [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
        [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h,int cmd);
        [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr hwnd,int index);
        [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd,out BoundsRect rect);
        [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd,StringBuilder cls,int len);
        [DllImport("user32.dll")] static extern bool ScreenToClient(IntPtr hwnd,ref Point p);
        [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr hwnd,IntPtr insertAfter,int x,int y,int width,int height,uint flags);
        [DllImport("user32.dll")] static extern bool SetLayeredWindowAttributes(IntPtr hwnd,uint color,byte alpha,uint flags);

        const int NOREDIRECTION=0x00200000,LAYERED=0x00080000,NOACTIVATE=0x08000000;
        readonly IntPtr parent, icons;
        readonly bool raised;
        IntPtr originalHandle,shellView;
        public event Action<IntPtr> RawMouse;
        Rectangle lastBounds;
        static readonly IntPtr Zero=IntPtr.Zero;
        public string LayoutName{get{return icons!=Zero?"Raised desktop":"WorkerW";}}
        Desktop(IntPtr target,IntPtr view,bool layered){
            parent=target;icons=view;raised=layered;TabStop=false;
            BackColor=Color.Black; AutoScroll=false;
        }
        protected override CreateParams CreateParams{
            get{
                var cp=base.CreateParams;
                cp.Parent=parent;
                cp.Style|=0x40000000|0x02000000|0x04000000; // Child, clip siblings and children.
                cp.Style&=~0x10000000; // Hide until the z-order has been assigned.
                cp.ExStyle|=NOACTIVATE|(raised?LAYERED:0);
                return cp;
            }
        }
        protected override void WndProc(ref Message message){
            if(message.Msg==0x84){message.Result=new IntPtr(-1);return;} // HTTRANSPARENT
            if(message.Msg==0x00ff&&RawMouse!=null)RawMouse(message.LParam); // WM_INPUT
            base.WndProc(ref message);
        }
        static IntPtr Child(IntPtr p,string cls){return FindWindowEx(p,Zero,cls,null);}
        public static Desktop Attach(bool preferWorker){
            IntPtr root=FindWindow("Progman",null);
            if(root==Zero)return null;
            IntPtr unused;
            SendMessageTimeout(root,0x052c,new IntPtr(13),new IntPtr(1),2,700,out unused);
            IntPtr iconView=Child(root,"SHELLDLL_DefView"),wall=Child(root,"WorkerW");
            bool modern=iconView!=Zero && ((GetWindowLong(root,-20)&NOREDIRECTION)!=0 || wall!=Zero);
            Desktop host=null;
            if(modern){
                host=preferWorker && wall!=Zero?new Desktop(wall,Zero,true):new Desktop(root,iconView,true);
            }else{
                // The classic layout uses a sibling WorkerW immediately behind the icon host.
                IntPtr iconParent=iconView!=Zero?root:Zero;
                if(iconParent==Zero){
                    IntPtr candidate=Zero;
                    while((candidate=FindWindowEx(Zero,candidate,"WorkerW",null))!=Zero){
                        iconView=Child(candidate,"SHELLDLL_DefView");
                        if(iconView!=Zero){iconParent=candidate;break;}
                    }
                }
                if(iconParent!=Zero){
                    IntPtr behind=FindWindowEx(Zero,iconParent,"WorkerW",null);
                    if(behind!=Zero && Child(behind,"SHELLDLL_DefView")==Zero)host=new Desktop(behind,Zero,false);
                }
            }
            if(host==null)return null;
            host.shellView=iconView;
            try{
                host.CreateControl();
                host.originalHandle=host.Handle;
                if(GetAncestor(host.originalHandle,1)!=host.parent)throw new InvalidOperationException("Explorer rejected the wallpaper.");
                if(host.raised&&!SetLayeredWindowAttributes(host.originalHandle,0,255,2))throw new InvalidOperationException("Desktop transparency is unavailable.");
                if(!host.RefreshPlacement(true))throw new InvalidOperationException("The wallpaper window could not be positioned.");
                return host;
            }catch{host.Dispose();throw;}
        }
        public bool IsShellSurface(IntPtr hit,out bool list){
            list=false;
            if(hit==Zero||!IsWindow(shellView))return false;
            if(hit==shellView||hit==parent||hit==GetAncestor(shellView,1))return true;
            if(GetAncestor(hit,1)!=shellView)return false;
            list=hit==Child(shellView,"SysListView32");
            return list;
        }
        public bool RefreshPlacement(bool force){
            if(IsDisposed||!IsHandleCreated || !IsWindow(originalHandle)||!IsWindow(parent))return false;
            if(!IsWindow(shellView))return false;
            Rectangle bounds=Screen.PrimaryScreen.Bounds;
            Point corner=bounds.Location;
            if(!ScreenToClient(parent,ref corner))return false;
            Rectangle target=new Rectangle(corner,bounds.Size);
            if(force||lastBounds!=target || (icons!=Zero && GetWindow(originalHandle,3)!=icons)){
                // GW_HWNDPREV=3. Keep the layered icon view directly above our surface.
                if(!SetWindowPos(originalHandle,icons,corner.X,corner.Y,bounds.Width,bounds.Height,0x0050))return false;
                lastBounds=target;
            }
            return true;
        }
        public static bool CoveredByFullscreen(){
            IntPtr front=GetForegroundWindow();
            if(front==Zero||!IsWindowVisible(front))return false;
            var cls=new StringBuilder(128);
            GetClassName(front,cls,cls.Capacity);
            string name=cls.ToString();
            if(name=="Progman"||name=="WorkerW"||name=="Shell_TrayWnd"||name=="Shell_SecondaryTrayWnd")return false;
            BoundsRect rect;
            if(!GetWindowRect(front,out rect))return false;
            var screen=Screen.PrimaryScreen.Bounds;
            return rect.left<=screen.Left && rect.top<=screen.Top && rect.right>=screen.Right && rect.bottom>=screen.Bottom;
        }
    }
}
