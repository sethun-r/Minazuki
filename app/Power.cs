using System;
using System.Management;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading.Tasks;

namespace Minazuki
{
    // Only read current values. Never send keys, set plans, or write firmware settings.
    internal sealed class PowerReader
    {
        [DllImport("powrprof.dll")] static extern uint PowerGetActiveScheme(IntPtr root,out IntPtr guid);
        [DllImport("powrprof.dll")] static extern uint PowerGetActualOverlayScheme(out Guid id);
        [DllImport("powrprof.dll")] static extern uint PowerReadFriendlyName(IntPtr root,IntPtr scheme,IntPtr group,IntPtr setting,[Out] byte[] buffer,ref uint bytes);
        [DllImport("kernel32.dll")] static extern IntPtr LocalFree(IntPtr p);
        private Task<Reading> request;
        private DateTime nextAsus,expires;
        private Profile last=Profile.Unknown;
        private string info="Checking";
        DateTime retry;
        public Reading Read(){
            // Keep optional platform queries outside the UI startup path. A
            // binding error can occur before a provider's own try block runs.
            if(DateTime.UtcNow>=retry){
                try{return ReadWindows();}
                catch(Exception ex){
                    retry=DateTime.UtcNow.AddMinutes(1);
                    Log.Add("Power detection unavailable. "+ex);
                }
            }
            return new Reading{asusInfo="Unavailable"};
        }
        Reading ReadWindows(){
            var r=new Reading();
            IntPtr ptr=IntPtr.Zero;
            try{
                if(PowerGetActiveScheme(IntPtr.Zero,out ptr)==0 && ptr!=IntPtr.Zero){
                    r.planId=((Guid)Marshal.PtrToStructure(ptr,typeof(Guid))).ToString();
                    uint count=2048;
                    byte[] bytes=new byte[count];
                    if(PowerReadFriendlyName(IntPtr.Zero,ptr,IntPtr.Zero,IntPtr.Zero,bytes,ref count)==0)
                        r.plan=Encoding.Unicode.GetString(bytes,0,(int)count).TrimEnd(new[]{'\0'}).Trim();
                }
            }catch(Exception){}
            finally{if(ptr!=IntPtr.Zero)LocalFree(ptr);}
            try{
                Guid id;
                if(PowerGetActualOverlayScheme(out id)==0)r.overlay=id.ToString();
            }catch(Exception){}
            // A slow WMI provider must not stall the UI or the power-plan reader.
            DateTime now=DateTime.UtcNow;
            if(request!=null && request.IsCompleted){
                var result=request.Status==TaskStatus.RanToCompletion?request.Result:null;
                last=result==null?Profile.Unknown:result.asus;
                info=result==null?"Unavailable":result.asusInfo;
                request=null;
                nextAsus=now.AddSeconds(last==Profile.Unknown?30:0.7);
                expires=now.AddSeconds(6);
            }
            if(request==null && now>=nextAsus){
                request=Task.Run((Func<Reading>)ReadAsus);
            }
            if(last!=Profile.Unknown && now>expires){last=Profile.Unknown;info="Timed out";}
            r.asus=last;r.asusInfo=info;return r;
        }
        static Reading ReadAsus(){
            var r=new Reading{asusInfo="Unavailable"};
            try{
                using(var query=new ManagementObjectSearcher(@"root\wmi","SELECT * FROM AsusAtkWmi_WMNB")){
                    query.Options.Timeout=TimeSpan.FromSeconds(2);
                    using(var devices=query.Get())
                    foreach(ManagementObject device in devices)
                    using(device)
                    using(var param=device.GetMethodParameters("DSTS")){
                        param["Device_ID"]=0x00120075u;
                        var options=new InvokeMethodOptions{Timeout=TimeSpan.FromSeconds(2)};
                        using(var result=device.InvokeMethod("DSTS",param,options)){
                            if(result==null || result["device_status"]==null)continue;
                            r.asus=Reading.DecodeAsus(Convert.ToUInt32(result["device_status"]));
                            if(r.asus!=Profile.Unknown){r.asusInfo=r.asus.ToString();break;}
                        }
                    }
                }
            }catch(UnauthorizedAccessException){r.asusInfo="Access restricted";}
             catch(ManagementException e){if(e.ErrorCode==ManagementStatus.AccessDenied)r.asusInfo="Access restricted";}
             catch(Exception){}
            return r;
        }
    }
}
