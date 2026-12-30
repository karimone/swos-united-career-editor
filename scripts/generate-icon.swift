import Foundation
import CoreGraphics
import ImageIO
import UniformTypeIdentifiers

// Original app icon. Drawn at 1024px; transparent corners suit macOS and other launchers.
let size = 1024
let colorSpace = CGColorSpaceCreateDeviceRGB()
let ctx = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8,
                    bytesPerRow: size * 4, space: colorSpace,
                    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
func color(_ r: CGFloat, _ g: CGFloat, _ b: CGFloat, _ a: CGFloat = 1) -> CGColor {
    CGColor(red: r, green: g, blue: b, alpha: a)
}
func fill(_ path: CGPath, _ c: CGColor) {
    ctx.addPath(path); ctx.setFillColor(c); ctx.fillPath()
}
func stroke(_ path: CGPath, _ c: CGColor, _ width: CGFloat) {
    ctx.addPath(path); ctx.setStrokeColor(c); ctx.setLineWidth(width); ctx.setLineJoin(.round); ctx.setLineCap(.round); ctx.strokePath()
}
func circle(_ x: CGFloat,_ y: CGFloat,_ r: CGFloat) -> CGPath {
    CGPath(ellipseIn: CGRect(x:x-r,y:y-r,width:r*2,height:r*2),transform:nil)
}
func polygon(_ points: [CGPoint]) -> CGPath {
    let path=CGMutablePath(); path.move(to: points[0])
    for p in points.dropFirst(){path.addLine(to:p)}
    path.closeSubpath(); return path
}
func regular(_ x:CGFloat,_ y:CGFloat,_ radius:CGFloat,_ n:Int,_ angle:CGFloat)->[CGPoint]{
    (0..<n).map { i in
        let a=angle+CGFloat(i)*2*CGFloat.pi/CGFloat(n)
        return CGPoint(x:x+radius*cos(a),y:y+radius*sin(a))
    }
}
let base=CGPath(roundedRect:CGRect(x:74,y:74,width:876,height:876),cornerWidth:205,cornerHeight:205,transform:nil)
ctx.saveGState()
ctx.setShadow(offset:CGSize(width:0,height:-17),blur:24,color:color(0,0.08,0.08,0.4))
fill(base,color(0.035,0.21,0.17))
ctx.restoreGState()
ctx.saveGState();ctx.addPath(base);ctx.clip()
let green=CGGradient(colorsSpace:colorSpace,colors:[color(0.035,0.48,0.34),color(0.018,0.18,0.16)] as CFArray,locations:[0,1])!
ctx.drawLinearGradient(green,start:CGPoint(x:220,y:950),end:CGPoint(x:800,y:70),options:[])
let pitch=CGPath(roundedRect:CGRect(x:167,y:167,width:690,height:690),cornerWidth:46,cornerHeight:46,transform:nil)
stroke(pitch,color(0.72,0.93,0.83,0.20),10)
let mid=CGMutablePath();mid.move(to:CGPoint(x:167,y:512));mid.addLine(to:CGPoint(x:857,y:512));stroke(mid,color(0.72,0.93,0.83,0.20),10)
stroke(circle(512,512,174),color(0.72,0.93,0.83,0.16),10)
ctx.restoreGState()
stroke(base,color(0.44,0.76,0.58,0.34),7)
// Football, offset left to make room for the editing pencil.
let cx:CGFloat=451, cy:CGFloat=565, r:CGFloat=253
let ball=circle(cx,cy,r)
ctx.saveGState();ctx.setShadow(offset:CGSize(width:0,height:-22),blur:23,color:color(0,0.06,0.07,0.55))
fill(ball,color(0.94,0.97,0.91));ctx.restoreGState()
ctx.saveGState();ctx.addPath(ball);ctx.clip()
let ballGradient=CGGradient(colorsSpace:colorSpace,colors:[color(1,1,0.96),color(0.71,0.84,0.78)] as CFArray,locations:[0,1])!
ctx.drawLinearGradient(ballGradient,start:CGPoint(x:cx-125,y:cy+200),end:CGPoint(x:cx+180,y:cy-240),options:[])
let dark=color(0.055,0.16,0.18)
let center=regular(cx,cy,105,5,CGFloat.pi/2)
for v in center {
    let dx=v.x-cx,dy=v.y-cy
    let edge=CGPoint(x:cx+dx*2.22,y:cy+dy*2.22)
    let seam=CGMutablePath();seam.move(to:v);seam.addLine(to:edge)
    stroke(seam,dark,16)
}
fill(polygon(center),dark)
for i in 0..<5{
    let a=CGFloat.pi/2+CGFloat(i)*2*CGFloat.pi/5
    let px=cx+252*cos(a),py=cy+252*sin(a)
    fill(polygon(regular(px,py,91,5,a+CGFloat.pi)),dark)
}
ctx.restoreGState()
stroke(ball,color(0.07,0.24,0.22),12)
// Golden pencil, diagonal, with a dark rim for small sizes.
ctx.saveGState()
ctx.translateBy(x:690,y:362);ctx.rotate(by:-CGFloat.pi/4)
let pencil=polygon([CGPoint(x:-62,y:-207),CGPoint(x:0,y:-292),CGPoint(x:62,y:-207),CGPoint(x:62,y:221),CGPoint(x:-62,y:221)])
ctx.setShadow(offset:CGSize(width:0,height:-12),blur:13,color:color(0,0.04,0.04,0.65))
fill(pencil,color(0.99,0.73,0.23));ctx.setShadow(offset:.zero,blur:0,color:nil)
stroke(pencil,color(0.075,0.20,0.18),14)
let stripe=CGPath(rect:CGRect(x:-46,y:-203,width:27,height:340),transform:nil)
fill(stripe,color(1,0.86,0.46))
let wood=polygon([CGPoint(x:-53,y:-207),CGPoint(x:0,y:-279),CGPoint(x:53,y:-207)])
fill(wood,color(0.98,0.86,0.66));fill(polygon([CGPoint(x:-19,y:-253),CGPoint(x:0,y:-279),CGPoint(x:19,y:-253)]),color(0.12,0.19,0.20))
let band=CGPath(rect:CGRect(x:-55,y:140,width:110,height:20),transform:nil);fill(band,color(0.53,0.34,0.10))
let cap=CGPath(roundedRect:CGRect(x:-55,y:159,width:110,height:56),cornerWidth:18,cornerHeight:18,transform:nil);fill(cap,color(0.96,0.60,0.18))
ctx.restoreGState()
let image=ctx.makeImage()!
let output=CommandLine.arguments.count>1 ? CommandLine.arguments[1] : "assets/app-icon.png"
let url=URL(fileURLWithPath:output) as CFURL
let dest=CGImageDestinationCreateWithURL(url,UTType.png.identifier as CFString,1,nil)!
CGImageDestinationAddImage(dest,image,nil);CGImageDestinationFinalize(dest)
