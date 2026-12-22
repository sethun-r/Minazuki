using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Threading.Tasks;
using Windows.Foundation;
using Windows.Media.Control;
using Windows.Storage.Streams;

namespace Minazuki
{
    internal sealed class Playback
    {
        public string title="",artist="",albumTitle="",thumbnail="",status="paused";
        public double position,duration;

        public bool SameSong(Playback other){
            return other!=null && other.title==title && other.artist==artist && other.albumTitle==albumTitle;
        }

        public void SetClock(double seconds,double length,double elapsed,double speed){
            duration=Math.Max(0,length);
            position=Math.Max(0,seconds+(status=="playing"?Math.Max(0,elapsed)*speed:0));
            if(duration>0)position=Math.Min(position,duration);
        }
    }

    // Run Windows media calls on a worker. Players can disappear or hang while
    // being queried. Neither case should stall Explorer or the settings window.
    internal sealed class WindowsPlayback
    {
        GlobalSystemMediaTransportControlsSessionManager manager;
        DateTime artworkRetry;
        static async Task<T> Wait<T>(IAsyncOperation<T> operation){
            var completion=new TaskCompletionSource<T>(TaskCreationOptions.RunContinuationsAsynchronously);
            operation.Completed=(item,state)=>{
                try{completion.TrySetResult(item.GetResults());}
                catch(Exception ex){completion.TrySetException(ex);}
            };
            var task=completion.Task;
            if(await Task.WhenAny(task,Task.Delay(3500)).ConfigureAwait(false)!=task){
                operation.Cancel();
                throw new TimeoutException();
            }
            return await task.ConfigureAwait(false);
        }

        static async Task<string> Cover(IRandomAccessStreamReference image){
            if(image==null)return "";
            using(var stream=await Wait(image.OpenReadAsync()).ConfigureAwait(false)){
                if(stream.Size==0 || stream.Size>8*1024*1024)return "";
                using(var reader=new DataReader(stream.GetInputStreamAt(0))){
                    var bytes=new byte[await Wait(reader.LoadAsync((uint)stream.Size)).ConfigureAwait(false)];
                    reader.ReadBytes(bytes);
                    using(var input=new MemoryStream(bytes))
                    using(var original=Image.FromStream(input)){
                        if((long)original.Width*original.Height>25000000)return "";
                        var scale=Math.Min(1.0,512.0/Math.Max(original.Width,original.Height));
                        using(var small=new Bitmap(Math.Max(1,(int)(original.Width*scale)),Math.Max(1,(int)(original.Height*scale))))
                        using(var output=new MemoryStream()){
                            using(var g=Graphics.FromImage(small)){
                                g.InterpolationMode=InterpolationMode.HighQualityBicubic;
                                g.DrawImage(original,0,0,small.Width,small.Height);
                            }
                            small.Save(output,ImageFormat.Jpeg);
                            return "data:image/jpeg;base64,"+Convert.ToBase64String(output.ToArray());
                        }
                    }
                }
            }
        }

        public async Task<Playback> Read(Playback previous){
            if(manager==null)manager=await Wait(GlobalSystemMediaTransportControlsSessionManager.RequestAsync()).ConfigureAwait(false);
            var session=manager.GetCurrentSession();
            if(session==null)return null;
            var props=await Wait(session.TryGetMediaPropertiesAsync()).ConfigureAwait(false);
            if(props==null||String.IsNullOrWhiteSpace(props.Title))return null;
            var track=new Playback{title=props.Title.Trim(),artist=(props.Artist??"").Trim(),albumTitle=(props.AlbumTitle??"").Trim()};
            if(track.SameSong(previous))track.thumbnail=previous.thumbnail;
            if(track.thumbnail==""&&(!track.SameSong(previous)||DateTime.UtcNow>=artworkRetry)){
                artworkRetry=DateTime.UtcNow.AddSeconds(8);
                try{track.thumbnail=await Cover(props.Thumbnail).ConfigureAwait(false);}catch(Exception){}
            }
            var player=session.GetPlaybackInfo();
            if(player!=null&&player.PlaybackStatus==GlobalSystemMediaTransportControlsSessionPlaybackStatus.Playing)track.status="playing";
            try{
                var timeline=session.GetTimelineProperties();
                if(timeline!=null){
                    double age=(DateTimeOffset.UtcNow-timeline.LastUpdatedTime).TotalSeconds;
                    double rate=player!=null?player.PlaybackRate??1:1;
                    track.SetClock((timeline.Position-timeline.StartTime).TotalSeconds,
                        (timeline.EndTime-timeline.StartTime).TotalSeconds,age>86400?0:age,rate);
                }
            }catch(Exception){} // Live streams may have no seekable timeline.
            return track;
        }
    }
}
