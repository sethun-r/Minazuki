using System;
using System.Collections.Generic;
using System.IO;
using System.Web.Script.Serialization;

namespace Minazuki
{
    // Names on the wire are also the keys of the original WebGL settings.
    public sealed class Options
    {
        public static readonly Dictionary<string, int[]> Limits = new Dictionary<string, int[]> {
            {"speed",new[]{10,200,100}}, {"transition",new[]{25,200,100}},
            {"motion",new[]{0,200,100}}, {"fps",new[]{15,120,60}},
            {"density",new[]{50,160,100}}, {"size",new[]{4,14,6}},
            {"particles",new[]{0,200,100}}, {"blood",new[]{0,200,100}},
            {"fog",new[]{0,200,100}}, {"glow",new[]{0,200,100}}, {"light",new[]{20,200,100}}
        };
        public Dictionary<string,int> sliders = new Dictionary<string,int>();
        public bool neutral = true, pauseFull = true, preferWorker = false;
        public string performance = "mono", source = "auto";
        public string silentKey = "", turboKey = "";
        public List<Paper> papers=new List<Paper>();
        public string silentPaper="",turboPaper="",performancePaper="";
        public Options(){ ResetArt(); }
        public Paper Find(string id){
            if(!Paper.ValidId(id))return null;
            return papers.Find(p=>p.id==id);
        }
        public bool Assign(string mode,string id){
            if(id!=""&&Find(id)==null)return false;
            switch(mode){
                case "silent":silentPaper=id;break;
                case "turbo":turboPaper=id;break;
                case "performance":performancePaper=id;break;
                case "all":silentPaper=turboPaper=performancePaper=id;break;
                default:return false;
            }
            return true;
        }
        public void Forget(string id){
            papers.RemoveAll(p=>p.id==id);
            if(silentPaper==id)silentPaper="";
            if(turboPaper==id)turboPaper="";
            if(performancePaper==id)performancePaper="";
        }
        public Paper Active(Profile mode,bool red){
            if(mode==Profile.Performance)return Find(performancePaper);
            if(mode==Profile.Turbo)return Find(turboPaper);
            if(mode==Profile.Silent)return Find(silentPaper);
            if(silentPaper==turboPaper && silentPaper==performancePaper)return Find(silentPaper);
            return Find(red?turboPaper:silentPaper);
        }
        public void ResetArt(){
            sliders.Clear();
            foreach(var item in Limits)sliders[item.Key]=item.Value[2];
            neutral=true;
        }
        public bool SetSlider(string key,int value){
            int[] limit;
            if(!Limits.TryGetValue(key,out limit))return false;
            sliders[key]=Math.Max(limit[0],Math.Min(limit[1],value));return true;
        }
        public void Normalize(){
            if(papers==null)papers=new List<Paper>();
            var seen=new HashSet<string>();
            papers.RemoveAll(p=>p==null||!p.Normalize()||!seen.Add(p.id));
            if(Find(silentPaper)==null)silentPaper="";
            if(Find(turboPaper)==null)turboPaper="";
            if(Find(performancePaper)==null)performancePaper="";
            var copy=sliders;
            sliders=new Dictionary<string,int>();
            foreach(var item in Limits){
                int n;
                SetSlider(item.Key,copy!=null && copy.TryGetValue(item.Key,out n)?n:item.Value[2]);
            }
            if(!ValidSource(source))source="auto";
            if(!ValidPerformance(performance))performance="mono";
            if(silentKey==null||silentKey.Length>128)silentKey="";
            if(turboKey==null||turboKey.Length>128||turboKey==silentKey)turboKey="";
        }
        public static bool ValidPerformance(string s){return s=="mono"||s=="red"||s=="hold";}
        public static bool ValidSource(string s){return s=="auto"||s=="asus"||s=="plan"||s=="windows";}
        public static Options Load(string path){
            try{
                if(File.Exists(path) && new FileInfo(path).Length<2097152){
                    Options settings=new JavaScriptSerializer().Deserialize<Options>(File.ReadAllText(path));
                    if(settings!=null){settings.Normalize();return settings;}
                }
            }catch(Exception){}
            return new Options();
        }
        public void Save(string path){
            string temp=path+".tmp";
            File.WriteAllText(temp,new JavaScriptSerializer().Serialize(this));
            if(File.Exists(path))File.Replace(temp,path,null);
            else File.Move(temp,path);
        }
    }

    public enum Profile { Unknown, Performance, Silent, Turbo }
    public sealed class Reading
    {
        public const string SilentId="64a64f24-65b9-4b56-befd-5ec1eaced9b3";
        public const string TurboId="6fecc5ae-f350-48a5-b669-b472cb895ccf";
        public const string Economy="961cc777-2547-4f9d-8174-7d86181b8a7a";
        public const string Fast="ded574b5-45a0-4f42-8737-46345c09c238";
        public const string Balanced="381b4222-f694-41f0-9685-ff5bb260df2e";
        public string planId="",plan="",overlay="";
        public Profile asus=Profile.Unknown;
        public string asusInfo="Checking";
        public string Key {
            get{
                if(planId==""&&overlay==""&&asus==Profile.Unknown)return "";
                return planId+"|"+overlay+"|"+asus.ToString();
            }
        }
        public static Profile DecodeAsus(uint raw){
            // Bit 16 reports presence. A missing / unsupported endpoint is not Balanced.
            if((raw&0x10000)==0 || raw>=0x80000000)return Profile.Unknown;
            switch(raw&0xffff){
                case 0:return Profile.Performance;
                case 1:return Profile.Turbo;
                case 2:return Profile.Silent;
                default:return Profile.Unknown;
            }
        }
        public Profile Plan {
            get{
                string name=(plan??"").ToLowerInvariant();
                if(name.Contains("silent") || name.Contains("quiet"))return Profile.Silent;
                if(name.Contains("turbo"))return Profile.Turbo;
                if(planId==TurboId)return Profile.Turbo;
                if(planId==SilentId)return Profile.Silent;
                if(planId==Balanced || name.Contains("balanced") || name.Contains("performance"))return Profile.Performance;
                if(planId=="a1841308-3541-4fab-bc81-f71556f20b4a" || name.Contains("power saver"))return Profile.Silent;
                return Profile.Unknown;
            }
        }
        public Profile WindowsMode {
            get{
                if(overlay==Fast)return Profile.Turbo;
                if(overlay==Economy)return Profile.Silent;
                if(overlay==Guid.Empty.ToString() || overlay==Balanced)return Profile.Performance;
                return Profile.Unknown;
            }
        }
        public string WindowsLabel {
            get{
                switch(WindowsMode){
                    case Profile.Turbo:return "Best performance";
                    case Profile.Silent:return "Best power efficiency";
                    case Profile.Performance:return "Balanced";
                    default:return "Unavailable";
                }
            }
        }
        public string Learn(Options o,bool turbo){
            if(Key=="")return "No mode data is available yet.";
            if(Key==(turbo?o.silentKey:o.turboKey))return "Both modes look identical. Wait for a different reading after switching, then try again.";
            if(turbo)o.turboKey=Key;else o.silentKey=Key;
            o.source="auto";
            return "";
        }
        public Profile Detect(Options o,out string source){
            switch(o.source){
                case "plan":source="Power plan";return Plan;
                case "asus":source="ASUS firmware";return asus;
                case "windows":source="Windows power mode";return WindowsMode;
            }
            source="Saved match";
            if(Key!="" && Key==o.silentKey)return Profile.Silent;
            if(Key!="" && Key==o.turboKey)return Profile.Turbo;
            // Prefer distinct Armoury Crate plans. Some firmware always reports zero.
            source="Power plan";
            if(Plan==Profile.Silent||Plan==Profile.Turbo)return Plan;
            source="ASUS firmware";
            if(asus==Profile.Turbo||asus==Profile.Silent)return asus;
            source="Windows power mode";
            if(WindowsMode==Profile.Turbo || WindowsMode==Profile.Silent)return WindowsMode;
            if(asus==Profile.Performance){source="ASUS firmware";return asus;}
            if(Plan==Profile.Performance){source="Power plan";return Plan;}
            if(WindowsMode==Profile.Performance)return WindowsMode;
            source="No readable mode";return Profile.Unknown;
        }
        public static bool IsRed(Profile p,Options o,bool previous){
            if(p==Profile.Silent)return false;
            if(p==Profile.Turbo)return true;
            if(p==Profile.Unknown || o.performance=="hold")return previous;
            return o.performance=="red";
        }
    }
}
