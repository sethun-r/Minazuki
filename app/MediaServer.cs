using System;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;
using Microsoft.Web.WebView2.Core;

namespace Minazuki
{
    // A WebView2 response stream for one requested range. Its positions are relative
    // to the requested interval. Seeks never expose bytes outside that interval.
    public sealed class MediaSlice : Stream
    {
        readonly string path;
        readonly long offset,count;
        long pos;
        FileStream file;
        bool disposed;
        public MediaSlice(string path,long offset,long count){this.path=path;this.offset=offset;this.count=count;}
        public static bool ParseRange(string value,long length,out long start,out long end){
            start=0;end=length-1;
            if(String.IsNullOrWhiteSpace(value))return true;
            var match=Regex.Match(value.Trim(),@"^bytes=(\d*)-(\d*)$",RegexOptions.IgnoreCase);
            if(!match.Success||length==0)return false;
            string left=match.Groups[1].Value,right=match.Groups[2].Value;
            long n;
            if(left==""){
                if(!Int64.TryParse(right,out n)||n<=0)return false;
                start=Math.Max(0,length-n);return true;
            }
            if(!Int64.TryParse(left,out start)||start>=length)return false;
            if(right!=""){
                if(!Int64.TryParse(right,out n)||n<start)return false;
                end=Math.Min(end,n);
            }
            return true;
        }
        public override int Read(byte[] buffer,int index,int length){
            lock(this){
                if(disposed)throw new ObjectDisposedException("MediaSlice");
                if(pos>=count||length==0)return 0;
                if(file==null)file=new FileStream(path,FileMode.Open,FileAccess.Read,FileShare.Read|FileShare.Delete,65536,FileOptions.SequentialScan);
                if(file.Position!=offset+pos)file.Position=offset+pos;
                int n=file.Read(buffer,index,(int)Math.Min(length,count-pos));pos+=n;
                if(pos>=count){file.Dispose();file=null;}
                return n;
            }
        }
        public override long Seek(long move,SeekOrigin origin){
            lock(this){
                if(disposed)throw new ObjectDisposedException("MediaSlice");
                long at=checked((origin==SeekOrigin.End?count:origin==SeekOrigin.Current?pos:0)+move);
                if(at<0)throw new IOException("Invalid seek.");
                return pos=at;
            }
        }
        protected override void Dispose(bool disposing){
            lock(this){disposed=true;if(disposing&&file!=null)file.Dispose();file=null;}
            base.Dispose(disposing);
        }
        public override bool CanRead{get{return !disposed;}}
        public override bool CanWrite{get{return false;}}
        public override bool CanSeek{get{return !disposed;}}
        public override long Length{get{return count;}}
        public override long Position{get{return pos;} set{Seek(value,SeekOrigin.Begin);}}
        public override void Flush(){}
        public override void SetLength(long value){throw new NotSupportedException();}
        public override void Write(byte[] b,int i,int n){throw new NotSupportedException();}
    }

    internal static class MediaServer
    {
        const string Documents="Content-Security-Policy: default-src 'self' data: blob:; script-src 'self' 'unsafe-inline' blob:; style-src 'self' 'unsafe-inline'; connect-src 'self' blob: data:; object-src 'none'; frame-src 'none'; base-uri 'self'; form-action 'none'; worker-src 'none'; frame-ancestors https://minazuki.example\r\n";
        public static void Attach(CoreWebView2 core,CoreWebView2Environment env,WallStore store,MusicFeed music){
            core.IsMuted=true;
            core.FrameNavigationStarting+=(s,e)=>{
                Uri u;
                if(e.Uri!="about:blank"&&(!Uri.TryCreate(e.Uri,UriKind.Absolute,out u)||WallStore.HostId(u)==""))e.Cancel=true;
            };
            core.AddWebResourceRequestedFilter("*",CoreWebView2WebResourceContext.All,CoreWebView2WebResourceRequestSourceKinds.All);
            core.WebResourceRequested+=async (s,e)=>{
                try{
                    var req=e.Request;
                    Uri uri=new Uri(req.Uri);
                    if(uri.Scheme=="data"||uri.Scheme=="blob"||uri.Scheme=="about"||uri.GetLeftPart(UriPartial.Authority)=="https://minazuki.example")return;
                    var id=WallStore.HostId(uri);
                    if(id!=""&&req.Method=="GET"&&uri.AbsolutePath=="/__minazuki/lyrics"){
                        var deferral=e.GetDeferral();
                        try{
                            var body=Encoding.UTF8.GetBytes(await music.LyricsFor(id,uri.Query=="?simple"));
                            e.Response=env.CreateWebResourceResponse(new MemoryStream(body),200,"OK",
                                "Content-Type: application/json; charset=utf-8\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff");
                        }catch(Exception){}finally{deferral.Complete();}
                        return;
                    }
                    string mime;
                    string local=store.Resolve(uri,out mime);
                    if(local==null || (req.Method!="GET"&&req.Method!="HEAD")){
                        e.Response=env.CreateWebResourceResponse(Stream.Null,404,"Not Found","Content-Length: 0");return;
                    }
                    long length=new FileInfo(local).Length,start,end;
                    string range=req.Headers.Contains("Range")?req.Headers.GetHeader("Range"):"";
                    if(!MediaSlice.ParseRange(range,length,out start,out end)){
                        e.Response=env.CreateWebResourceResponse(Stream.Null,416,"Range Not Satisfiable","Content-Range: bytes */"+length);return;
                    }
                    bool partial=range.Length>0;
                    long bytes=end-start+1;
                    string headers="Content-Type: "+mime+"\r\nContent-Length: "+bytes+"\r\nCache-Control: no-store\r\nAccept-Ranges: bytes\r\nX-Content-Type-Options: nosniff\r\n";
                    if(mime=="text/html"||mime=="image/svg+xml")headers+=Documents;
                    if(partial)headers+="Content-Range: bytes "+start+"-"+end+"/"+length+"\r\n";
                    Stream content=req.Method=="HEAD"?Stream.Null:new MediaSlice(local,start,bytes);
                    e.Response=env.CreateWebResourceResponse(content,partial?206:200,partial?"Partial Content":"OK",headers);
                }catch(Exception ex){
                    Log.Add("Wallpaper resource: "+ex.Message);
                    e.Response=env.CreateWebResourceResponse(Stream.Null,404,"Not Found","Content-Length: 0");
                }
            };
        }
    }
}
