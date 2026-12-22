using System;
using System.IO;
using Minazuki;

class ProfileTests
{
    static int count;
    static void Check(bool pass,string name){
        if(!pass)throw new Exception(name);
        count++;
    }
    static void Main(){
        string file=Path.Combine(Path.GetTempPath(),"minazuki-"+Guid.NewGuid()+".json"),source;
        var defaults=new Options();
        var sample=new Reading();
        Check(sample.Detect(defaults,out source)==Profile.Unknown,"empty");
        Check(sample.Learn(defaults,true)!="","missing readings");
        Check(Reading.DecodeAsus(0)==Profile.Unknown,"absent bit");
        Check(Reading.DecodeAsus(0xfffffffe)==Profile.Unknown,"unknown ID");
        Check(Reading.DecodeAsus(65537)==Profile.Turbo,"Turbo WMI");
        Check(Reading.DecodeAsus(65538)==Profile.Silent,"Silent WMI");
        Check(Reading.DecodeAsus(65536)==Profile.Performance,"balanced WMI");
        sample.plan="ASUS Silent";sample.asus=Profile.Performance;sample.overlay=Reading.Fast;
        Check(sample.Detect(defaults,out source)==Profile.Silent,"Silent plan precedence");
        sample.plan="Turbo";
        Check(sample.Detect(defaults,out source)==Profile.Turbo,"Turbo plan precedence");
        sample.plan="Custom";sample.planId=Reading.SilentId;
        Check(sample.Detect(defaults,out source)==Profile.Silent,"Silent ID");
        sample.planId=Reading.TurboId;
        Check(sample.Detect(defaults,out source)==Profile.Turbo,"Turbo ID");
        sample.planId=Reading.Balanced;sample.asus=Profile.Silent;
        Check(sample.Detect(defaults,out source)==Profile.Silent,"shared scheme");
        sample.asus=Profile.Turbo;
        Check(sample.Detect(defaults,out source)==Profile.Turbo,"firmware mode override");
        sample.asus=Profile.Unknown;
        Check(sample.Detect(defaults,out source)==Profile.Turbo,"performance overlay");
        sample.overlay=Reading.Economy;
        Check(sample.Detect(defaults,out source)==Profile.Silent,"efficiency overlay");
        sample.overlay=Guid.Empty.ToString();
        Check(sample.Detect(defaults,out source)==Profile.Performance,"neutral overlay");
        Check(!Reading.IsRed(Profile.Silent,defaults,true),"Turbo to Silent");
        Check(Reading.IsRed(Profile.Turbo,defaults,false),"Silent to Turbo");
        Check(!Reading.IsRed(Profile.Performance,defaults,true),"default performance");
        defaults.performance="hold";
        Check(Reading.IsRed(Profile.Performance,defaults,true),"hold previous");
        defaults.performance="red";
        Check(Reading.IsRed(Profile.Performance,defaults,false),"red performance");
        Check(Reading.IsRed(Profile.Unknown,defaults,true),"temporary loss");
        Check(sample.Learn(defaults,false)==""&&sample.Detect(defaults,out source)==Profile.Silent,"save Silent");
        Check(sample.Learn(defaults,true)!=""&&defaults.turboKey=="","reject identical readings");
        sample.planId=Guid.NewGuid().ToString();
        Check(sample.Learn(defaults,true)==""&&sample.Detect(defaults,out source)==Profile.Turbo,"learn turbo");
        defaults.source="asus";
        Check(sample.Detect(defaults,out source)==Profile.Unknown,"forced source");
        defaults.source="auto";
        defaults.SetSlider("fps",999);defaults.SetSlider("speed",0);defaults.SetSlider("transition",150);
        Check(defaults.sliders["fps"]==120&&defaults.sliders["speed"]==10,"saturating limits");
        Check(!defaults.SetSlider("bad",5)&&defaults.sliders.Count==11,"valid keys");
        try{
            defaults.Save(file);
            var reloaded=Options.Load(file);
            Check(reloaded.sliders["transition"]==150&&reloaded.turboKey==sample.Key,"restore mode and settings");
            reloaded.ResetArt();reloaded.Save(file);
            Check(Options.Load(file).sliders["transition"]==100,"save after reset");
            File.WriteAllText(file,"{broken");
            Check(Options.Load(file).sliders.Count==11,"recover corrupted settings");
            File.WriteAllText(file,"{\"source\":\"bad\",\"sliders\":{\"fps\":1}}");
            var repaired=Options.Load(file);
            Check(repaired.source=="auto"&&repaired.sliders["fps"]==15&&repaired.sliders.Count==11,"normalization");
        }finally{if(File.Exists(file))File.Delete(file);}
        Console.WriteLine(count+" tests passed.");
    }
}
