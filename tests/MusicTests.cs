using System;
using System.Linq;
using System.IO;
using System.Web.Script.Serialization;
using Minazuki;
using NAudio.Wave;

class MusicTests
{
    static int count;
    static void Check(bool ok,string label){
        if(!ok)throw new Exception(label);
        count++;
    }
    static void TestSpectrum(){
        const int rate=48000,size=2048;
        var analyzer=new Spectrum(WaveFormat.CreateIeeeFloatWaveFormat(rate,2));
        Check(analyzer.Read()==null,"idle output");
        var data=new float[size*2];
        for(int i=0;i<size;i++){
            data[i*2]=(float)(0.55*Math.Sin(2*Math.PI*8*i/size));
            data[i*2+1]=(float)(0.23*Math.Sin(2*Math.PI*180*i/size));
        }
        var bytes=new byte[data.Length*4];
        Buffer.BlockCopy(data,0,bytes,0,bytes.Length);
        analyzer.Add(bytes,bytes.Length);
        var levels=analyzer.Read();
        int left=levels.Take(64).Max(),right=levels.Skip(64).Max();
        Check(levels.Length==128&&levels.All(n=>n>=0&&n<=65535),"128 bounded bands");
        Check(left>35000&&left<37000&&right>14000&&right<16000,"independent channel amplitudes");
        Check(Array.IndexOf(levels,left)<28&&Array.IndexOf(levels,right,64)>104,"left bass, right treble");
        analyzer.Add(new byte[bytes.Length],bytes.Length);
        Check(analyzer.Read().All(n=>n==0),"silence");
        analyzer=new Spectrum(new WaveFormat(rate,16,1));
        var mono=data.Where((v,i)=>i%2==0).Select(v=>(short)(v*32767)).ToArray();
        Buffer.BlockCopy(mono,0,bytes,0,size*2);
        analyzer.Add(bytes,size*2);
        levels=analyzer.Read();
        Check(levels.Max()>35000&&levels.Take(64).SequenceEqual(levels.Skip(64)),"mono PCM mirrors channels");
    }
    static void Main(string[] args){
        TestSpectrum();
        var track=new Playback{title="One",status="playing"};
        track.SetClock(10,60,2,1.5);
        Check(track.position==13&&track.duration==60,"elapsed position with playback speed");
        track.SetClock(59,60,4,1);
        Check(track.position==60,"end of track");
        track.status="paused";
        track.SetClock(7,60,4,1);
        Check(track.position==7,"paused clock");
        track.SetClock(-1,0,4,1);
        Check(track.position==0&&track.duration==0,"unseekable");
        Check(track.SameSong(new Playback{title="One"})&&!track.SameSong(null)&&
            !track.SameSong(new Playback{title="One",artist="Another"}),"cover reuse");
        var json=new JavaScriptSerializer();
        var fake=json.Deserialize<Paper>("{\"Cosmo\":true,\"music\":true,\"onlineLyrics\":true}");
        Check(!MusicFeed.Enabled(fake)&&!MusicFeed.Enabled(null),"saved settings cannot grant access");
        var item=new Paper{cosmo=true};
        Check(MusicFeed.Enabled(item)&&!item.onlineLyrics,"recognized package defaults");
        item.music=false;
        Check(!MusicFeed.Enabled(item),"media disabled");
        if(args.Length==1){
            var scratch=Path.Combine(Path.GetTempPath(),Guid.NewGuid().ToString("N"));
            var store=new WallStore(scratch);
            try{
                var p=store.Import(args[0]);
                Check(MusicFeed.Enabled(p)&&!p.onlineLyrics,"Cosmo recognized");
                p.onlineLyrics=true;p.mouseInteraction=false;
                var copy=json.Deserialize<Paper>(json.Serialize(p));
                Check(!copy.Cosmo&&store.Identify(copy)&&copy.onlineLyrics&&!copy.mouseInteraction,"upgrade and settings");
                string mime;
                var js=store.Resolve(new Uri(new Uri(p.Url),"js/app.js"),out mime);
                File.AppendAllText(js,"// modified");
                Check(!store.Identify(copy)&&!MusicFeed.Enabled(copy),"modified script rejected");
            }finally{Directory.Delete(scratch,true);}
        }
        Console.WriteLine(count+" music tests passed.");
    }
}
