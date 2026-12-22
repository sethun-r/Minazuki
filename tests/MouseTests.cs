using System;
using System.IO;
using System.Collections.Generic;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using Minazuki;

class MouseTests
{
    static int count;
    static void Check(bool ok,string name){
        if(!ok)throw new Exception(name);
        count++;
    }
    static void Main(string[] args){
        var data=new List<string>();
        var errors=new List<Exception>();
        var done=Task.FromResult(0);
        var route=new MouseRoute(s=>{data.Add(s);return done;},errors.Add);
        var web=new Paper{id=new string('a',32),kind="web"};
        var image=new Paper{id=new string('b',32),kind="image"};
        Check(MouseRoute.Target(null,"",false)=="","built-in ignores mouse");
        Check(MouseRoute.Target(web,web.id,false)==web.id,"import default on");
        Check(MouseRoute.Target(web,image.id,false)=="","loading another item");
        Check(MouseRoute.Target(web,web.id,true)=="","paused");
        web.mouseInteraction=false;
        Check(MouseRoute.Target(web,web.id,false)==""&&MouseRoute.Target(image,image.id,false)==image.id,"per-item setting");
        var js=new JavaScriptSerializer();
        Func<int,string,object> field=(i,key)=>js.Deserialize<Dictionary<string,object>>(data[i])[key];
        Func<int,string> kind=i=>(string)field(i,"type");
        route.Reset(false);
        route.Sample(false,true,0,0,1);
        route.Sample(true,true,60,90,1.5);
        route.Sample(true,false,60,90,1.5);
        Check(data.Count==0,"drag from an icon or another app is ignored");
        route.Reset(true);
        route.Sample(true,true,20,40,1);
        route.Sample(true,false,20,40,1);
        Check(data.Count==0,"no press on enable mid-drag");
        route.Sample(true,false,120,150,1.5);
        route.Sample(true,true,120,150,1.5);
        route.Sample(true,true,360,270,1.5);
        route.Sample(true,false,360,270,1.5);
        Check(data.Count==4&&kind(0)=="mouseMoved"&&kind(1)=="mousePressed"&&kind(2)=="mouseMoved"&&kind(3)=="mouseReleased","ordered drag");
        Check(Convert.ToDouble(field(0,"x"))==80&&Convert.ToDouble(field(2,"y"))==180,"150% DPI mapping");
        Check((int)field(2,"buttons")==1&&(int)field(3,"buttons")==0&&(int)field(3,"clickCount")==1,"button states");
        route.Sample(true,true,120,150,1.5);
        route.Sample(true,false,120,150,1.5);
        Check(data.Count==6&&kind(4)=="mousePressed"&&kind(5)=="mouseReleased","fast click");
        if(args.Length!=0)File.WriteAllText(args[0],"["+String.Join(",",data)+"]");
        data.Clear();
        route.Sample(true,false,120,150,1.5,120);
        Check(data.Count==1&&kind(0)=="mouseWheel"&&(int)field(0,"deltaY")==120&&(int)field(0,"deltaX")==0&&
            Convert.ToDouble(field(0,"x"))==80&&(string)field(0,"button")=="none","scroll on desktop at 150% DPI");
        route.Sample(false,false,120,150,1.5,-120);
        Check(data.Count==2&&kind(1)=="mouseMoved","do not scroll over an app or icon");
        route.Sample(true,false,120,150,1.5);
        data.Clear();
        route.Sample(true,true,20,20,1);
        route.Sample(false,true,81,72,1);
        route.Sample(true,true,51,52,1);
        route.Sample(true,false,51,52,1);
        Check(data.Count==3&&kind(2)=="mouseReleased"&&Convert.ToDouble(field(2,"x"))<0,"leave desktop cancels drag");
        data.Clear();
        route.Sample(true,true,40,40,1);
        route.Reset(false);
        Check(kind(0)=="mouseMoved"&&kind(1)=="mousePressed"&&kind(3)=="mouseReleased","switch cancels current press");

        var hold=new TaskCompletionSource<int>();
        data.Clear();
        route=new MouseRoute(s=>{data.Add(s);return hold.Task;},errors.Add);
        route.Sample(true,false,1,1,1);
        route.Sample(true,true,1,1,1);
        for(int x=2;x<300;x++)route.Sample(true,true,x,20,1);
        route.Sample(true,false,300,20,1);
        Check(data.Count==1,"single delivery in flight");
        hold.SetResult(0);
        Check(data.Count==4&&kind(1)=="mousePressed"&&kind(3)=="mouseReleased"&&Convert.ToDouble(field(2,"x"))==299,"backlog coalesces moves only");
        data.Clear();
        hold=new TaskCompletionSource<int>();
        route=new MouseRoute(s=>{
            data.Add(s);
            return s.Contains("mousePressed")?hold.Task:done;
        },errors.Add);
        route.Sample(true,true,16,32,1);
        route.Sample(true,false,16,32,1);
        route.Reset(false);
        hold.SetResult(0);
        Check(data.Count==4&&kind(3)=="mouseReleased"&&Convert.ToDouble(field(3,"x"))<0,"disable during in-flight press");
        Check(errors.Count==0,"no dispatch errors");
        Console.WriteLine(count+" mouse routing tests passed.");
    }
}
