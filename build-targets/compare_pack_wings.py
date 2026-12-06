#!/usr/bin/env python3
"""Compare visible Minecraft cape/wing texels using the pinned Java and Rust implementations."""
import argparse
import json
from pathlib import Path
import re
import subprocess
from PIL import Image

PIN = "5830503dfce07eb272a58754f3d748ba77415107"
CAPE_BUFFER = Path("Common/src/main/java/customskinloader/fake/FakeCapeBuffer.java")
JAVA_METHODS = ("attachElytra", "withElytraPixels", "resetImageFormat", "scaleImage")

def java_method(code, name):
    start = re.search(r"^    private [^\n]*?\b" + name + r"\(", code, re.MULTILINE).start()
    end = code.index("\n    }", start) + len("\n    }")
    return code[start:end]

def java_oracle(upstream, output):
    revision = subprocess.check_output(["git", "-C", str(upstream), "rev-parse", "HEAD"], text=True).strip()
    if revision != PIN:
        raise ValueError(f"Expected Java CSL {PIN}, got {revision}")
    code = subprocess.check_output(["git", "-C", str(upstream), "show", f"{PIN}:{CAPE_BUFFER.as_posix()}"], encoding="utf8")
    methods = "\n".join(java_method(code, name) for name in JAVA_METHODS)
    output.write_text("""import java.awt.image.BufferedImage;
import java.io.File;
import java.util.function.BiPredicate;
import javax.imageio.ImageIO;

class CapeOracle {
    static final class FakeImage {
        final BufferedImage data;
        FakeImage(BufferedImage data) { this.data = data; }
        FakeImage createImage(int w, int h) {
            return new FakeImage(new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB));
        }
        int getWidth() { return data.getWidth(); }
        int getHeight() { return data.getHeight(); }
        int getRGBA(int x, int y) { return data.getRGB(x, y); }
        void setRGBA(int x, int y, int rgba) { data.setRGB(x, y, rgba); }
        void close() {}
    }
    FakeImage image;
    double ratioX, ratioY;
""" + methods + """
    public static void main(String[] args) throws Exception {
        CapeOracle oracle = new CapeOracle();
        for (int i = 0; i < args.length; i += 3) {
            FakeImage cape = new FakeImage(ImageIO.read(new File(args[i])));
            FakeImage wing = new FakeImage(ImageIO.read(new File(args[i + 1])));
            oracle.image = resetImageFormat(cape, 0, 0, 22, 17);
            oracle.attachElytra(resetImageFormat(wing, 22, 0, 46, 22));
            ImageIO.write(oracle.image.data, "PNG", new File(args[i + 2]));
        }
    }
}
""", encoding="utf8")

def texture(path, size, is_wing, translucent):
    img = Image.new("RGBA", size)
    sx, sy = size[0] // 64, size[1] // 32
    for y in range(size[1]):
        for x in range(size[0]):
            a, b = x // sx, y // sy
            if is_wing and not (22 <= a < 46 and b < 22 and (b >= 2 or 24 <= a < 44)):
                continue
            if not is_wing and not (a < 22 and b < 17):
                continue
            alpha = 255 if not translucent else [0, 96, 192, 255][(x * 3 + y * 5) % 4]
            img.putpixel((x, y), ((x*7)%256, (y*13)%256, (x+y*3)%256, alpha))
    img.save(path)

def visible(image, x, y, target):
    """Nearest sampling at the Java-composite texel center across the same UV."""
    w,h = image.size
    size_x,size_y = target
    rgba = image.getpixel((((2*x+1)*w)//(2*size_x), ((2*y+1)*h)//(2*size_y)))
    return rgba if rgba[3] else (0,0,0,0)

def tally(java, cape, wing):
    w,h = java.size
    sx,sy = w//64,h//32
    res = {"cape_texels":0,"wing_texels":0,"cape_mismatches":0,"wing_mismatches":0,
           "cape_alpha_mismatches":0,"wing_alpha_mismatches":0}
    for y in range(h):
        for x in range(w):
            a,b=x//sx,y//sy
            if a<22 and b<17:
                key,image = "cape",cape
            elif 22<=a<46 and b<22 and (b>=2 or 24<=a<44):
                key,image = "wing",wing
            else:
                continue
            actual = visible(image,x,y,(w,h))
            expected = visible(java,x,y,(w,h))
            res[key+"_texels"] += 1
            res[key+"_mismatches"] += actual!=expected
            res[key+"_alpha_mismatches"] += actual[3]!=expected[3]
    return res

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream", type=Path)
    parser.add_argument("probe", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--java", default="java")
    parser.add_argument("--wsl-user", help="Build the Rust probe under WSL and run Java/Pillow on Windows")
    args=parser.parse_args()

    def path_for_wsl(path):
        d = Path(path).resolve()
        return f"/mnt/{d.drive[0].lower()}/" + Path(*d.parts[1:]).as_posix()

    def run_probe(paths):
        if args.wsl_user:
            command = ["wsl", "-d", "Ubuntu", "-u", args.wsl_user, "--exec", *map(path_for_wsl, paths)]
        else:
            command = paths
        subprocess.run(command, check=True)

    args.work.mkdir()
    oracle=args.work/"CapeOracle.java"
    java_oracle(args.upstream,oracle)
    cases = [
        ("same", (64,32), (64,32), False),
        ("same_alpha", (128,64), (128,64), True),
        ("power_of_two", (256,128), (64,32), True),
        ("nonsquare", (64,64), (192,64), True),
        ("three_to_four", (256,128), (192,96), True),
        ("mixed_axes", (192,128), (256,96), True),
    ]
    run = [args.java,str(oracle)]
    for name,cape_size,wing_size,translucent in cases:
        folder=args.work/name
        folder.mkdir()
        cape,wing = folder/"cape.png", folder/"wings.png"
        texture(cape,cape_size,False,translucent)
        texture(wing,wing_size,True,translucent)
        run.extend([str(cape),str(wing),str(folder/"java.png")])
        run_probe([args.probe,cape,wing,folder])
    subprocess.run(run,check=True)
    summary={}
    for name,cs,ws,_ in cases:
        with Image.open(args.work/name/"java.png") as java, Image.open(args.work/name/"rust-cape.png") as cape, Image.open(args.work/name/"rust-wing.png") as wing:
            summary[name]={"cape_size":cs,"wing_size":ws,**tally(java.convert("RGBA"),cape.convert("RGBA"),wing.convert("RGBA"))}
    (args.work/"comparison.json").write_text(json.dumps(summary,indent=2)+"\n",encoding="utf8")
    print(json.dumps(summary,indent=2))
    different = [name for name, row in summary.items() if row["cape_mismatches"] or row["wing_mismatches"]]
    assert not different, different

if __name__=="__main__":
    main()
