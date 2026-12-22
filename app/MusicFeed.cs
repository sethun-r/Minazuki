using System;
using System.Net.Http;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows.Forms;

namespace Minazuki
{
    // A single feed serves the two views, even if both show the same wallpaper.
    // Only the trusted parent pages receive native messages. They forward them
    // to the specific, currently visible Cosmo iframe.
    internal sealed class MusicFeed : IDisposable
    {
        readonly Timer timer=new Timer{Interval=33};
        readonly JavaScriptSerializer json=new JavaScriptSerializer();
        readonly HttpClient http=new HttpClient(new HttpClientHandler{AllowAutoRedirect=false,UseCookies=false}){
            Timeout=TimeSpan.FromSeconds(7),MaxResponseContentBufferSize=1024*1024
        };
        Paper desktop,preview;
        Page scene,ui;
        Playback last;
        WindowsPlayback reader;
        OutputMeter output;
        DateTime nextPoll;
        int generation;
        bool busy,resend,hadAudio;
        Task<string> lyrics,simplified;
        public MusicFeed(){timer.Tick+=(s,e)=>Tick();}
        internal static bool Enabled(Paper p){return p!=null&&p.Cosmo&&p.music;}
        public void SetTargets(Paper active,Page view,Paper selected,Page settings){
            active=Enabled(active)&&view!=null&&view.Ready?active:null;
            selected=Enabled(selected)&&settings!=null&&settings.Ready?selected:null;
            if(active!=desktop||selected!=preview)Resend();
            desktop=active;scene=active==null?null:view;
            preview=selected;ui=selected==null?null:settings;
            if(active==null&&selected==null){
                if(timer.Enabled)Stop();
            }else if(!timer.Enabled){
                output=new OutputMeter();
                timer.Start();
            }
        }
        public void Resend(){resend=true;nextPoll=DateTime.MinValue;}
        void Stop(){
            timer.Stop();generation++;busy=hadAudio=false;
            if(output!=null)output.Dispose();
            output=null;reader=null;last=null;lyrics=simplified=null;
            desktop=preview=null;scene=ui=null;
        }
        void Send(object data){
            if(desktop!=null)scene.Send(json.Serialize(new{type="music",id=desktop.id,data}));
            if(preview!=null)ui.Send(json.Serialize(new{type="music",id=preview.id,data}));
        }
        void Tick(){
            if(!timer.Enabled)return;
            if(!busy&&DateTime.UtcNow>=nextPoll)Poll();
            var levels=output.Read();
            if(levels!=null||hadAudio)Send(new{audio=levels??new int[128]});
            hadAudio=levels!=null;
        }
        async void Poll(){
            busy=true;
            var epoch=generation;
            var previous=last;
            var source=reader;
            Playback current=null;
            try{
                current=await Task.Run(async ()=>{
                    if(source==null)source=new WindowsPlayback();
                    return await source.Read(previous).ConfigureAwait(false);
                });
            }catch(Exception){source=null;}
            if(generation!=epoch)return;
            reader=source;busy=false;
            nextPoll=DateTime.UtcNow.AddMilliseconds(source==null?4000:800);
            bool changed=current==null?previous!=null:!current.SameSong(previous);
            if(changed)lyrics=simplified=null;
            last=current;
            if(resend||changed||(current!=null&&current.thumbnail!=previous.thumbnail)){
                Send(new{track=current});
                resend=false;
            }
            if(current!=null)Send(new{timeline=new{current.position,current.duration,current.status}});
        }

        // The iframe cannot choose a server or supply query text. Even a local
        // request must belong to a live target with a separate opt-in.
        static bool MayLookup(Paper p,string id){
            return Enabled(p)&&p.id==id&&p.onlineLyrics;
        }
        public async Task<string> LyricsFor(string id,bool simple){
            if(!MayLookup(desktop,id)&&!MayLookup(preview,id))return "[]";
            var track=last;
            if(track==null)return "[]";
            string title=track.title,artist=track.artist;
            int split=artist.IndexOf(" — ",StringComparison.Ordinal);
            if(split>0&&track.albumTitle=="")artist=artist.Substring(0,split).Trim();
            else if(track.albumTitle!=""&&artist.Length>track.albumTitle.Length&&artist.EndsWith(track.albumTitle,StringComparison.Ordinal))
                artist=artist.Substring(0,artist.Length-track.albumTitle.Length).TrimEnd(' ','-','—');
            if(simple){
                title=Regex.Replace(title,@"\s*[\(\[][^\)\]]*(feat|ft\.|with |remaster|version|edit|live|bonus|deluxe|mix|from )[^\)\]]*[\)\]]","",RegexOptions.IgnoreCase);
                title=Regex.Replace(title,@"\s+-\s+[^-]*(remaster|version|edit|single|live|mix)[^-]*$","",RegexOptions.IgnoreCase).Trim();
                if(title==track.title)return "[]";
            }
            var task=simple?(simplified??(simplified=Lookup(title,artist))):(lyrics??(lyrics=Lookup(title,artist)));
            string result=await task;
            return track.SameSong(last)&&(MayLookup(desktop,id)||MayLookup(preview,id))?result:"[]";
        }
        async Task<string> Lookup(string title,string artist){
            if(title.Length==0||title.Length>512||artist.Length>512)return "[]";
            try{
                var url="https://lrclib.net/api/search?track_name="+Uri.EscapeDataString(title)+"&artist_name="+Uri.EscapeDataString(artist);
                using(var request=new HttpRequestMessage(HttpMethod.Get,url)){
                    request.Headers.UserAgent.ParseAdd("Minazuki/1.1 (+https://github.com/sethun-r/Minazuki)");
                    using(var response=await http.SendAsync(request).ConfigureAwait(false)){
                        if(!response.IsSuccessStatusCode)return "[]";
                        var body=await response.Content.ReadAsStringAsync().ConfigureAwait(false);
                        return body.TrimStart().StartsWith("[",StringComparison.Ordinal)?body:"[]";
                    }
                }
            }catch(Exception){return "[]";}
        }
        public void Dispose(){Stop();timer.Dispose();http.Dispose();}
    }
}
