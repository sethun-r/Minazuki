using System;
using System.Collections.Generic;
using System.Threading.Tasks;
using System.Web.Script.Serialization;

namespace Minazuki
{
    // Screen-space input is converted to viewport CSS pixels here. WebView2
    // then handles hit testing, iframe coordinates, pointer capture and clicks.
    internal sealed class MouseRoute
    {
        sealed class Packet
        {
            public string type,button;
            public double x,y;
            public int buttons,clickCount,deltaX,deltaY;
        }

        readonly Func<string,Task> send;
        readonly Action<Exception> error;
        readonly JavaScriptSerializer json=new JavaScriptSerializer();
        readonly LinkedList<Packet> queue=new LinkedList<Packet>();
        bool busy,inside,dragging,held,browserDown;

        public MouseRoute(Func<string,Task> dispatch,Action<Exception> failed){
            send=dispatch;error=failed;
        }

        public static string Target(Paper active,string readyId,bool paused){
            if(paused||active==null||!active.mouseInteraction||active.id!=readyId)return "";
            return active.id;
        }

        // Enabling a wallpaper mid-drag must never invent a press on it.
        public void Reset(bool buttonHeld){
            queue.Clear();
            // A release could have been queued behind an in-flight press.
            // Only unwind state already sent to the browser.
            dragging=browserDown;
            inside|=dragging;
            Leave();
            held=buttonHeld;
        }

        void Leave(){
            if(!inside)return;
            // Move off the document first so a mouse-up outside the desktop
            // releases pointer capture without activating the last button.
            Push("mouseMoved",-1,-1,dragging);
            if(dragging)Push("mouseReleased",-1,-1,false);
            inside=dragging=false;
        }

        public void Sample(bool onDesktop,bool down,int left,int top,double scale,int wheel=0){
            bool changed=down!=held;
            held=down;
            if(!onDesktop){Leave();return;}
            if(!changed&&down&&!dragging)return;
            if(changed&&!down&&!dragging)return;
            double x=left/scale,y=top/scale;
            if(!inside){
                inside=true;
                Push("mouseMoved",x,y,false);
                if(!changed&&wheel==0)return;
            }
            if(changed)dragging=down;
            if(wheel==0||changed)Push(!changed?"mouseMoved":down?"mousePressed":"mouseReleased",x,y,dragging);
            if(wheel!=0)Push("mouseWheel",x,y,dragging,wheel);
        }

        void Push(string type,double x,double y,bool down,int wheel=0){
            bool move=type=="mouseMoved";
            var packet=new Packet {type=type,x=x,y=y,buttons=down?1:0,
                button=wheel!=0||move&&!down?"none":"left",clickCount=move||wheel!=0?0:1,deltaX=0,deltaY=wheel};
            // Keep only the newest pending position between consecutive edges.
            if(move&&queue.Last!=null&&queue.Last.Value.type=="mouseMoved")
                queue.Last.Value=packet;
            else queue.AddLast(packet);
            if(!busy)Drain();
        }

        async void Drain(){
            busy=true;
            try{
                while(queue.Count!=0){
                    var packet=queue.First.Value;
                    queue.RemoveFirst();
                    if(packet.type=="mousePressed")browserDown=true;
                    if(packet.type=="mouseReleased")browserDown=false;
                    // CDP commands can finish out of order if issued concurrently.
                    await send(json.Serialize(packet));
                }
            }catch(Exception ex){
                queue.Clear();
                inside=dragging=false;
                error(ex);
            }finally{busy=false;}
        }
    }
}
