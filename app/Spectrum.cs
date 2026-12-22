using System;
using NAudio.CoreAudioApi;
using NAudio.Dsp;
using NAudio.Wave;

namespace Minazuki
{
    // Retain just the most recent FFT window. Expose only band levels to the page.
    internal sealed class Spectrum
    {
        const int Size=2048,Bands=64;
        readonly int stride,sampleSize,right;
        readonly bool floating;
        readonly float[] leftSamples=new float[Size],rightSamples=new float[Size],window=new float[Size];
        readonly Complex[] bins=new Complex[Size];
        readonly int[] edges=new int[Bands+1];
        int head;
        long written;
        public Spectrum(WaveFormat format){
            floating=format.Encoding==WaveFormatEncoding.IeeeFloat;
            stride=format.BlockAlign;
            sampleSize=format.BitsPerSample/8;
            right=format.Channels>1?sampleSize:0;
            if((floating&&sampleSize!=4)||(!floating&&(format.Encoding!=WaveFormatEncoding.Pcm||sampleSize<2||sampleSize>4)))
                throw new NotSupportedException("Unsupported output mix format");
            for(int i=0;i<Size;i++)window[i]=(float)(0.5-0.5*Math.Cos(2*Math.PI*i/(Size-1)));
            for(int i=0;i<=Bands;i++){
                var hz=25*Math.Pow(640,i/(double)Bands);
                edges[i]=Math.Max(1,Math.Min(Size/2-1,(int)Math.Round(hz*Size/format.SampleRate)));
            }
        }
        float Sample(byte[] b,int offset){
            if(floating)return BitConverter.ToSingle(b,offset);
            if(sampleSize==2)return BitConverter.ToInt16(b,offset)/32768f;
            if(sampleSize==3)return ((b[offset]<<8)|(b[offset+1]<<16)|(b[offset+2]<<24))/2147483648f;
            return BitConverter.ToInt32(b,offset)/2147483648f;
        }
        public void Add(byte[] data,int length){
            lock(leftSamples){
                for(int i=0;i+stride<=length;i+=stride){
                    leftSamples[head]=Sample(data,i);
                    rightSamples[head]=Sample(data,i+right);
                    head=(head+1)%Size;
                }
                written=DateTime.UtcNow.Ticks;
            }
        }
        void Transform(float[] samples,int start,int[] result,int offset){
            for(int i=0;i<Size;i++){
                bins[i].X=samples[(start+i)%Size]*window[i];
                bins[i].Y=0;
            }
            FastFourierTransform.FFT(true,11,bins);
            for(int b=0;b<Bands;b++){
                float power=0;
                int end=Math.Max(edges[b]+1,edges[b+1]);
                for(int i=edges[b];i<end;i++)power=Math.Max(power,bins[i].X*bins[i].X+bins[i].Y*bins[i].Y);
                double value=Math.Sqrt(power)*4;
                result[b+offset]=value>0?(int)Math.Round(Math.Min(1,value)*65535):0;
            }
        }
        public int[] Read(){
            lock(leftSamples){
                if(written==0||DateTime.UtcNow.Ticks-written>TimeSpan.TicksPerMillisecond*250)return null;
                var result=new int[128];
                Transform(leftSamples,head,result,0);
                Transform(rightSamples,head,result,64);
                return result;
            }
        }
    }

    internal sealed class OutputMeter : IDisposable
    {
        // Use a short buffer on the default render endpoint. Loopback never
        // opens a microphone, creates a recording file or changes the mix.
        sealed class OutputCapture : WasapiCapture
        {
            public OutputCapture(MMDevice device):base(device,false,40){}
            protected override AudioClientStreamFlags GetAudioClientStreamFlags(){
                return AudioClientStreamFlags.Loopback|base.GetAudioClientStreamFlags();
            }
        }
        OutputCapture capture;
        MMDevice endpoint;
        Spectrum meter;
        DateTime checkDevice;
        public int[] Read(){
            if(DateTime.UtcNow>=checkDevice){
                checkDevice=DateTime.UtcNow.AddSeconds(4);
                try{
                    using(var service=new MMDeviceEnumerator()){
                        var device=service.GetDefaultAudioEndpoint(DataFlow.Render,Role.Multimedia);
                        if(endpoint!=null&&device.ID==endpoint.ID&&capture!=null&&capture.CaptureState!=CaptureState.Stopped)
                            device.Dispose();
                        else{
                            Stop();
                            endpoint=device;
                            capture=new OutputCapture(endpoint);
                            var spectrum=new Spectrum(capture.WaveFormat);
                            capture.DataAvailable+=(sender,args)=>spectrum.Add(args.Buffer,args.BytesRecorded);
                            capture.StartRecording();
                            meter=spectrum;
                        }
                    }
                }catch(Exception){Stop();}
            }
            return meter==null?null:meter.Read();
        }
        void Stop(){
            if(capture!=null)try{capture.Dispose();}catch(Exception){}
            if(endpoint!=null)try{endpoint.Dispose();}catch(Exception){}
            capture=null;endpoint=null;meter=null;
        }
        public void Dispose(){Stop();}
    }
}
