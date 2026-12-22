using Minazuki;
using System;
using System.IO;
using System.IO.Compression;
using System.Web.Script.Serialization;
using System.Linq;

class LibraryTests
{
    static int tests;
    static void Verify(bool ok,string why){if(!ok)throw new Exception(why);tests++;}
    static void MakeZip(string path,string entry,string content){
        using(var f=new FileStream(path,FileMode.Create))
        using(var zip=new ZipArchive(f,ZipArchiveMode.Create))
        using(var w=new StreamWriter(zip.CreateEntry(entry).Open()))w.Write(content);
    }
    static void Main(string[] args){
        string temp=Path.Combine(Path.GetTempPath(),"MinazukiTest-"+Guid.NewGuid().ToString("N"));
        string folder=Path.Combine(temp,"papers");
        var store=new WallStore(folder);
        try{
            var o=new Options();
            var path=Path.Combine(temp,"settings.json");
            File.WriteAllText(path,"{\"sliders\":{\"speed\":125},\"performance\":\"red\",\"turboKey\":\"remembered\"}");
            o=Options.Load(path);
            Verify(o.papers.Count==0&&o.sliders["speed"]==125&&o.performance=="red"&&o.turboKey=="remembered","v1.0 settings");
            var mp4=Path.Combine(temp,"City #1.mp4");
            File.WriteAllBytes(mp4,Enumerable.Range(0,100).Select(v=>(byte)v).ToArray());
            var video=store.Import(mp4);o.papers.Add(video);
            Verify(video.kind=="video"&&video.name=="City #1","label");
            string mime;string file=store.Resolve(new Uri(video.Url),out mime);
            Verify(File.Exists(file)&&file!=mp4&&mime=="video/mp4","Local copy");
            using(var stream=new MediaSlice(file,33,14)){
                byte[] dest=new byte[26];Verify(stream.Read(dest,0,26)==14&&dest[0]==33&&dest[13]==46,"slice length");
                Verify(stream.Read(dest,0,1)==0,"bounded read");
                stream.Seek(-2,SeekOrigin.End);Verify(stream.ReadByte()==45,"relative seek");
            }
            long first,last;
            Verify(MediaSlice.ParseRange("bytes=25-",100,out first,out last)&&first==25&&last==99,"open ended range");
            Verify(MediaSlice.ParseRange("bytes=-15",100,out first,out last)&&first==85&&last==99,"suffix range");
            Verify(MediaSlice.ParseRange("bytes=5-900",100,out first,out last)&&last==99,"clamped range");
            Verify(!MediaSlice.ParseRange("bytes=100-",100,out first,out last),"out of range");
            Verify(!MediaSlice.ParseRange("bytes=19-10",100,out first,out last),"reversed range");
            var zip=Path.Combine(temp,"Night.zip");
            MakeZip(zip,"Top level/Deep #2/index.html","<!doctype html><title>Wallpaper</title>");
            var web=store.Import(zip);o.papers.Add(web);
            Verify(web.kind=="web"&&File.Exists(store.Resolve(new Uri(web.Url),out mime))&&mime=="text/html","Web nested folders");
            var legacy=new JavaScriptSerializer().Deserialize<Paper>("{\"kind\":\"web\"}");
            Verify(legacy.mouseInteraction&&web.mouseInteraction&&video.mouseInteraction,"old and new imports default to enabled");
            var custom=Path.Combine(temp,"Stars.web");
            File.WriteAllText(custom,"<!doctype html><canvas></canvas>");
            var html=store.Import(custom);
            Verify(html.kind=="web"&&File.Exists(store.Resolve(new Uri(html.Url),out mime))&&mime=="text/html","HTML .web");
            store.Remove(html.id);
            File.Copy(zip,custom,true);
            var bundle=store.Import(custom);
            Verify(bundle.kind=="web"&&bundle.entry==web.entry,"ZIP .web");
            store.Remove(bundle.id);
            File.WriteAllText(custom,"unknown format");
            bool invalidWeb=false;
            try{store.Import(custom);}catch(InvalidDataException){invalidWeb=true;}
            Verify(invalidWeb,"unknown .web payload");
            web.mouseInteraction=false;
            Verify(o.Assign("all",video.id)&&o.Active(Profile.Silent,false)==video&&o.Active(Profile.Turbo,true)==video&&o.Active(Profile.Performance,false)==video,"all modes");
            Verify(o.Assign("turbo",web.id)&&o.Active(Profile.Turbo,true)==web&&o.Active(Profile.Silent,false)==video,"different modes");
            Verify(!o.Assign("silent","invalid"),"bad selection rejected");
            video.rate=150;video.fit="contain";video.colors=true;
            o.Save(path);
            var js=new JavaScriptSerializer().Serialize(o);
            Verify(js.Contains("\"Url\""),"URL exported to renderer");
            o=Options.Load(path);
            Verify(!o.Find(web.id).mouseInteraction&&o.Find(video.id).mouseInteraction,"saved mouse interaction per wallpaper");
            Verify(o.papers.Count==2&&o.Find(video.id).rate==150&&o.Find(video.id).colors&&o.Find(video.id).fit=="contain"&&o.turboPaper==web.id,"catalog restored");
            o.Forget(video.id);store.Remove(video.id);
            Verify(o.silentPaper==""&&o.performancePaper==""&&o.turboPaper==web.id&&!File.Exists(file)&&File.Exists(mp4),"remove only managed copy");
            Verify(store.Resolve(new Uri("https://unauthorized.example/index.html"),out mime)==null,"host scope");
            foreach(var bad in new[]{"../escape.html","D:/bad.html","/absolute.html","..\\escape.html","a/file.html:extra","CON.txt","x/./index.html","base/dir./index.html"}){
                MakeZip(zip,bad,"abc");bool rejected=false;
                try{store.Import(zip);}catch(InvalidDataException){rejected=true;}
                Verify(rejected,"unsafe path "+bad);
            }
            MakeZip(zip,"wallpaper.exe","unused");bool failed=false;
            try{store.Import(zip);}catch(InvalidDataException){failed=true;}
            Verify(failed&&Directory.GetDirectories(folder).Length==1,"unsupported project cleanup");
            Verify(o.Assign("all","")&&o.Active(Profile.Turbo,true)==null,"restore native animation");
            if(args.Length>1){
                var fixtures=new WallStore(args[0]);
                var imported=args.Skip(1).Select(fixtures.Import).ToList();
                File.WriteAllText(Path.Combine(args[0],"catalog.json"),new JavaScriptSerializer().Serialize(imported));
                foreach(var item in imported){
                    Verify(File.Exists(fixtures.Resolve(new Uri(item.Url),out mime)),"fixture routing");
                    Console.WriteLine(item.name+"  "+item.entry+"  "+mime);
                }
            }
            Console.WriteLine(tests+" import and playback-source tests passed.");
        }finally{Directory.Delete(temp,true);}
    }
}
