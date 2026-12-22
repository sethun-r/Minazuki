using System;
using System.Collections.Generic;
using System.IO;
using System.Security.Cryptography;
using System.Text;
using System.IO.Compression;
using System.Linq;
using System.Text.RegularExpressions;
using System.Web.Script.Serialization;

namespace Minazuki
{
    public sealed class Paper
    {
        public string id="", name="", entry="", kind="", fit="cover";
        public int rate=100, brightness=100;
        public bool colors;
        // Field initializer also applies when loading an older catalog without this key.
        public bool mouseInteraction=true;
        public bool music=true,onlineLyrics;
        // Only the local package check grants the bridge. Never load it from settings.
        internal bool cosmo;
        public bool Cosmo {get{return cosmo;}}
        public static bool ValidId(string id){
            return id!=null && Regex.IsMatch(id,@"\A[0-9a-f]{32}\z");
        }
        public static string TypeOf(string file){
            switch(Path.GetExtension(file).ToLowerInvariant()){
                case ".mp4":case ".m4v":case ".webm":return "video";
                case ".webp":case ".gif":case ".png":case ".jpg":case ".jpeg":case ".apng":return "image";
                case ".htm":case ".html":return "web";
                default:return "";
            }
        }
        public bool Normalize(){
            if(!ValidId(id)||String.IsNullOrWhiteSpace(name)||!WallStore.SafeRelative(entry))return false;
            kind=TypeOf(entry);if(kind=="")return false;
            if(name.Length>98)name=name.Substring(0,98);
            if(fit!="contain" && fit!="fill")fit="cover";
            rate=Math.Max(25,Math.Min(300,rate));
            brightness=Math.Max(10,Math.Min(180,brightness));
            return true;
        }
        public string Url{
            get{return "https://"+id+".paper.example/"+String.Join("/",entry.Split(new[]{'/'}).Select(Uri.EscapeDataString));}
        }
    }

    public sealed class WallStore
    {
        readonly string root;
        public WallStore(string folder){
            root=Path.GetFullPath(folder);
            Directory.CreateDirectory(root);
        }
        static readonly Dictionary<string,string> Formats=new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase){
            {".mp4","video/mp4"},{".m4v","video/mp4"},{".webm","video/webm"},
            {".gif","image/gif"},{".jpg","image/jpeg"},{".jpeg","image/jpeg"},
            {".png","image/png"},{".apng","image/apng"},{".webp","image/webp"},{".avif","image/avif"},
            {".svg","image/svg+xml"},{".ico","image/x-icon"},{".html","text/html"},{".htm","text/html"},
            {".css","text/css"},{".js","text/javascript"},{".mjs","text/javascript"},{".json","application/json"},
            {".txt","text/plain"},{".vert","text/plain"},{".frag","text/plain"},{".glsl","text/plain"},
            {".woff","font/woff"},{".woff2","font/woff2"},{".otf","font/otf"},{".ttf","font/ttf"},
            {".ogg","audio/ogg"},{".wav","audio/wav"},{".mp3","audio/mpeg"},
            {".gltf","model/gltf+json"},{".glb","model/gltf-binary"},{".bin","application/octet-stream"}
        };
        public static string Mime(string name){
            string value;
            return Formats.TryGetValue(Path.GetExtension(name),out value)?value:"";
        }
        public static bool SafeRelative(string name){
            if(String.IsNullOrWhiteSpace(name)||name.Length>512||name.IndexOfAny(new[]{'\\',':','*','?','"','<','>','|','\0'})>=0)return false;
            foreach(string part in name.Split(new[]{'/'})){
                if(part.Length==0 || part.Length>240 || part.EndsWith(" ") || part.EndsWith(".") || part.Any(char.IsControl))return false;
                if(Regex.IsMatch(part.Split(new[]{'.'})[0].Trim(),@"^(CON|PRN|AUX|NUL|LPT[0-9¹²³]|COM[0-9¹²³]|CONIN\$|CONOUT\$)$",RegexOptions.IgnoreCase))return false;
            }
            return true;
        }
        static string Under(string folder,string name){
            if(!SafeRelative(name))throw new InvalidDataException("That archive contains an invalid file path.");
            string full=Path.GetFullPath(Path.Combine(folder,name.Replace('/',Path.DirectorySeparatorChar)));
            if(!full.StartsWith(folder+Path.DirectorySeparatorChar,StringComparison.OrdinalIgnoreCase))
                throw new InvalidDataException("Invalid wallpaper location.");
            return full;
        }
        static string Pick(string folder,List<string> files){
            foreach(string file in files.OrderBy(s=>s.Length)){
                string leaf=Path.GetFileName(file);
                if(!leaf.Equals("project.json",StringComparison.OrdinalIgnoreCase)&&!leaf.Equals("LivelyInfo.json",StringComparison.OrdinalIgnoreCase))continue;
                try{
                    string path=Under(folder,file);if(new FileInfo(path).Length>262144)continue;
                    var meta=new JavaScriptSerializer().Deserialize<Dictionary<string,object>>(File.ReadAllText(path));
                    foreach(string key in new[]{"file","FileName","filename"}){
                        object obj;
                        if(!meta.TryGetValue(key,out obj)||!(obj is string))continue;
                        string rel=((string)obj).Replace('\\','/');
                        while(rel.StartsWith("./",StringComparison.Ordinal))rel=rel.Substring(2);
                        string target=file.Substring(0,file.Length-leaf.Length)+rel;
                        string match=files.FirstOrDefault(f=>String.Equals(f,target,StringComparison.OrdinalIgnoreCase));
                        if(match!=null && Paper.TypeOf(match)!="")return match;
                    }
                }catch(Exception){}
            }
            string page=files.Where(f=>Paper.TypeOf(f)=="web")
                .OrderBy(f=>Path.GetFileNameWithoutExtension(f).Equals("index",StringComparison.OrdinalIgnoreCase)?0:1)
                .ThenBy(f=>f.Length).FirstOrDefault();
            if(page!=null)return page;
            string movie=files.Where(f=>Paper.TypeOf(f)=="video"||Paper.TypeOf(f)=="image")
                .Where(f=>!Regex.IsMatch(Path.GetFileNameWithoutExtension(f),@"^(preview|thumbnail|thumb|cover|icon|screenshot)(\d*)$",RegexOptions.IgnoreCase))
                .OrderBy(f=>Paper.TypeOf(f)=="video"?0:1).ThenByDescending(f=>new FileInfo(Under(folder,f)).Length).FirstOrDefault();
            if(movie==null)throw new InvalidDataException("No playable wallpaper found. Use an HTML project or a supported video or image.");
            return movie;
        }
        static string Unpack(string file,string folder){
            var files=new List<string>();
            var seen=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            long remaining=2147483648L;
            byte[] buffer=new byte[81920];
            using(var stream=File.OpenRead(file))
            using(var archive=new ZipArchive(stream,ZipArchiveMode.Read)){
                if(archive.Entries.Count>4096)throw new InvalidDataException("Use a ZIP with up to 4096 entries.");
                foreach(var entry in archive.Entries){
                    var name=entry.FullName.Replace('\\','/');
                    while(name.StartsWith("./",StringComparison.Ordinal))name=name.Substring(2);
                    if(name.EndsWith("/")||name.StartsWith("__MACOSX/")||Path.GetFileName(name).StartsWith("._"))continue;
                    if(!SafeRelative(name))throw new InvalidDataException("That ZIP contains an invalid path. Check the archive and try again.");
                    if(Mime(name)=="")continue;
                    if(!seen.Add(name))throw new InvalidDataException("The ZIP contains duplicate file names.");
                    if(entry.Length>remaining)throw new InvalidDataException("Extracted wallpapers must fit within 2 GB.");
                    string dest=Under(folder,name);
                    Directory.CreateDirectory(Path.GetDirectoryName(dest));
                    using(var read=entry.Open())
                    using(var write=new FileStream(dest,FileMode.CreateNew,FileAccess.Write,FileShare.None)){
                        int n;
                        while((n=read.Read(buffer,0,buffer.Length))>0){
                            remaining-=n;
                            if(remaining<0||write.Length+n>entry.Length)throw new InvalidDataException("Invalid ZIP size.");
                            write.Write(buffer,0,n);
                        }
                        if(write.Length!=entry.Length)throw new InvalidDataException("The ZIP contains an incomplete file.");
                    }
                    files.Add(name);
                }
            }
            return Pick(folder,files);
        }
        // A .web extension alone doesn't specify a format. Accept offline HTML
        // and ZIP-based projects through the same paths as their usual suffixes.
        static string WebFormat(string file){
            using(var stream=File.OpenRead(file)){
                if(stream.ReadByte()=='P' && stream.ReadByte()=='K')return ".zip";
                stream.Position=0;
                using(var reader=new StreamReader(stream)){
                    char[] start=new char[4096];
                    string head=new string(start,0,reader.ReadBlock(start,0,start.Length));
                    if(Regex.IsMatch(head,@"^\s*<(?:!doctype\s+html\b|!--|(?:html|head|meta|title|body|canvas|div|style|script|link|svg)\b)",RegexOptions.IgnoreCase))
                        return ".html";
                }
            }
            throw new InvalidDataException("A .web file must contain offline HTML or a ZIP wallpaper project.");
        }
        // DesktopHut Cosmo Media Player Pro v1.02. Verify the executable assets
        // independently of the archive name, compression and parent directory.
        static readonly string[] CosmoFiles={"index.html","css/style.css","js/analyzer.js","js/app.js",
            "js/flow.js","js/lyrics.js","js/palette.js","js/settings-panel.js"};
        public bool Identify(Paper paper){
            paper.cosmo=false;
            if(paper.kind!="web"||!String.Equals(Path.GetFileName(paper.entry),"index.html",StringComparison.OrdinalIgnoreCase))return false;
            try{
                var entry=new Uri(paper.Url);
                string mime;
                if(Resolve(new Uri(entry,"js/settings-panel.js"),out mime)==null)return false;
                using(var sha=SHA256.Create())
                using(var hashes=new MemoryStream()){
                    foreach(var file in CosmoFiles){
                        var path=Resolve(new Uri(entry,file),out mime);
                        if(path==null||new FileInfo(path).Length>65536)return false;
                        var digest=sha.ComputeHash(Encoding.UTF8.GetBytes(File.ReadAllText(path).Replace("\r\n","\n")));
                        hashes.Write(digest,0,digest.Length);
                    }
                    var key=BitConverter.ToString(sha.ComputeHash(hashes.ToArray())).Replace("-","").ToLowerInvariant();
                    paper.cosmo=key=="8300a8a2054b45453626f9d7bbba37f11e9af8580f6bd4ac96e77ccac881e20d";
                }
            }catch(IOException){}catch(UnauthorizedAccessException){}catch(CryptographicException){}
            return paper.Cosmo;
        }
        public Paper Import(string file){
            var p=new Paper{id=Guid.NewGuid().ToString("N"),name=Path.GetFileNameWithoutExtension(file)};
            string folder=Under(root,p.id);
            if(Directory.Exists(folder))throw new IOException("Choose the file again.");
            Directory.CreateDirectory(folder);
            try{
                string ext=Path.GetExtension(file).ToLowerInvariant();
                if(ext==".web")ext=WebFormat(file);
                if(ext==".zip")p.entry=Unpack(file,folder);
                else{
                    p.entry="wallpaper"+ext;
                    if(Paper.TypeOf(p.entry)=="")throw new InvalidDataException("That format is not supported.");
                    File.Copy(file,Under(folder,p.entry),false);
                }
                if(new FileInfo(Under(folder,p.entry)).Length==0 || !p.Normalize())
                    throw new InvalidDataException("This wallpaper is empty or incomplete.");
                if(Identify(p))p.name="Cosmo Media Player Pro (v1.02)";
                return p;
            }catch{
                try{Directory.Delete(folder,true);}catch(IOException){}
                throw;
            }
        }
        public void Remove(string id){
            if(!Paper.ValidId(id))throw new InvalidDataException("Invalid wallpaper.");
            string folder=Under(root,id);
            if(Directory.Exists(folder))Directory.Delete(folder,true);
        }
        public static string HostId(Uri uri){
            if(uri==null || uri.Scheme!="https"||!uri.IsDefaultPort || !uri.Host.EndsWith(".paper.example",StringComparison.Ordinal))return "";
            string id=uri.Host.Split(new[]{'.'})[0];
            return Paper.ValidId(id)&&uri.Host==id+".paper.example"?id:"";
        }
        public string Resolve(Uri uri,out string mime){
            mime="";
            string id=HostId(uri);
            if(id=="")return null;
            string rel=Uri.UnescapeDataString(uri.AbsolutePath.Substring(1));
            if(!SafeRelative(rel))return null;
            mime=Mime(rel);
            if(mime=="")return null;
            string path=Under(root,id);
            foreach(var part in rel.Split(new[]{'/'})){
                if(!Directory.Exists(path)||(File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)return null;
                path=Path.Combine(path,part);
            }
            if(!File.Exists(path)||(File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)return null;
            return path;
        }
    }
}
