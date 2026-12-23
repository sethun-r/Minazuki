"""Bake the supplied figure's luminance and coverage for the native renderer."""
from pathlib import Path
from playwright.sync_api import sync_playwright
import base64, os, shutil, zlib

root = Path(__file__).resolve().parents[1]
with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=os.environ.get('CHROMIUM') or shutil.which('chromium'))
    page = browser.new_page()
    page.add_script_tag(path=str(root/'wallpaper/assets/figure.js'))
    data = page.evaluate("""async()=>{
        const image = new Image();
        image.src = 'data:image/svg+xml;charset=utf-8,'+encodeURIComponent(figure());
        await image.decode();
        const c = document.createElement('canvas');
        c.width = c.height = 800;
        const g = c.getContext('2d',{willReadFrequently:true});
        g.drawImage(image,0,0,800,800);
        const rgba = g.getImageData(0,0,800,800).data;
        let packed = '';
        for(let i=0;i<rgba.length;i+=4) packed += String.fromCharCode(rgba[i],rgba[i+3]);
        return btoa(packed);
    }""")
    browser.close()
pixels = base64.b64decode(data)
assert len(pixels)==800*800*2 and max(pixels[1::2])==255
(root/'app/figure.rg.z').write_bytes(zlib.compress(pixels,9))
