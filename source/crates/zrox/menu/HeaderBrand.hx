import flash.display.GradientType;
import flash.display.Loader;
import flash.display.Shape;
import flash.display.Sprite;
import flash.events.Event;
import flash.events.IOErrorEvent;
import flash.geom.Matrix;
import flash.net.URLRequest;

/** A game texture displayed using the same Scaleform loader as showroom previews. */
private class HeaderTexture extends Sprite {
	var loaded:Loader;
	var pending:Loader;
	var path = "";
	var areaWidth = 0.0;
	var areaHeight = 0.0;
	public var onReady:Null<Bool->Void>;

	public function new() {
		super();
		mouseEnabled = mouseChildren = false;
	}

	public function arrange(left:Float, top:Float, width:Float, height:Float) {
		x = left;
		y = top;
		areaWidth = width;
		areaHeight = height;
		resize();
	}

	function resize() {
		if (loaded != null) {
			loaded.width = areaWidth;
			loaded.height = areaHeight;
		}
	}

	public function showTexture(value:String) {
		if (path == value) return;
		path = value;
		if (pending != null) {
			var obsolete = pending;
			pending = null;
			try { obsolete.close(); } catch (error:Dynamic) {}
			removeChild(obsolete);
		}
		if (value == "") {
			clearLoaded();
			return;
		}
		var loader = new Loader();
		pending = loader;
		loader.visible = false;
		addChild(loader);
		var completed:Event->Void = null;
		var failed:IOErrorEvent->Void = null;
		completed = function(_) {
			loader.contentLoaderInfo.removeEventListener(Event.COMPLETE, completed);
			loader.contentLoaderInfo.removeEventListener(IOErrorEvent.IO_ERROR, failed);
			if (pending != loader) return;
			pending = null;
			clearLoaded();
			loaded = loader;
			resize();
			loaded.visible = true;
			if (onReady != null) onReady(true);
		};
		failed = function(_) {
			loader.contentLoaderInfo.removeEventListener(Event.COMPLETE, completed);
			loader.contentLoaderInfo.removeEventListener(IOErrorEvent.IO_ERROR, failed);
			if (pending == loader) {
				removeChild(loader);
				pending = null;
			}
		};
		loader.contentLoaderInfo.addEventListener(Event.COMPLETE, completed);
		loader.contentLoaderInfo.addEventListener(IOErrorEvent.IO_ERROR, failed);
		try {
			loader.load(new URLRequest(value));
		} catch (error:Dynamic) {
			failed(null);
		}
	}

	function clearLoaded() {
		if (loaded != null) {
			removeChild(loaded);
			loaded.unload();
			loaded = null;
			if (onReady != null) onReady(false);
		}
	}

}

class HeaderBrand extends Sprite {
	static inline var DEFAULT_ACCENT = 0xF74593;
	var fallback = new Shape();
	var backdrop = new HeaderTexture();
	var contrast = new Shape();
	var fallbackLogo = new Shape();
	var logo = new HeaderTexture();
	var logoGroup = new Sprite();
	var shine = new Shape();
	var logoX = 0.0;
	var logoY = 0.0;
	var logoW = 0.0;
	var logoH = 0.0;
	var animated = false;
	var projected = false;
	var sweepMatrix = new Matrix();
	var rule = new Shape();
	var outline = new HeaderWordmark();
	var lastWidth = 0.0;
	var lastHeight = 0.0;
	var lastWithTitle = false;
	var lastTint = -1;
	var lastLogoScale = 0.0;

	public function new() {
		super();
		mouseEnabled = mouseChildren = false;
		addChild(fallback);
		addChild(backdrop);
		addChild(contrast);
		logoGroup.addChild(fallbackLogo);
		logoGroup.addChild(logo);
		logoGroup.addChild(shine);
		addChild(logoGroup);
		addChild(rule);
		logo.onReady = function(ready) { fallbackLogo.visible = !ready; };
	}

	public function images(backdropPath:String, logoPath:String) {
		backdrop.showTexture(backdropPath);
		logo.showTexture(logoPath);
	}

	public function arrange(left:Float, top:Float, width:Float, height:Float, withTitle:Bool, tint:Int, logoScale:Float) {
		x = left;
		y = top;
		if (width == lastWidth && height == lastHeight && withTitle == lastWithTitle && tint == lastTint && logoScale == lastLogoScale) return;
		lastWidth = width;
		lastHeight = height;
		lastWithTitle = withTitle;
		lastTint = tint;
		lastLogoScale = logoScale;
		var color = tint < 0 ? DEFAULT_ACCENT : tint;
		var shade = new Matrix();
		shade.createGradientBox(width, height, Math.PI / 2, 0, 0);
		fallback.graphics.clear();
		fallback.graphics.beginGradientFill(GradientType.LINEAR, [0x240E37, 0x10071C], [1.0, 1.0], [0, 255], shade);
		fallback.graphics.drawRect(0, 0, width, height);
		fallback.graphics.endFill();
		backdrop.arrange(0, 0, width, height);

		var logoWidth = Math.min(width * 0.96, Math.min(width * 0.82, 330) * logoScale);
		var logoHeight = logoWidth * 89 / 576;
		var logoLeft = (width - logoWidth) / 2;
		var logoTop = ((withTitle ? 50 : height - 6) - logoHeight) / 2;
		logoW = logoWidth;
		logoH = logoHeight;
		logoX = logoLeft + logoW / 2;
		logoY = logoTop + logoH / 2;
		logoGroup.x = logoX;
		logoGroup.y = logoY;
		fallbackLogo.graphics.clear();
		drawOutline(-logoW / 2, -logoH / 2, logoW, logoH, tint);
		logo.arrange(-logoW / 2, -logoH / 2, logoW, logoH);

		contrast.graphics.clear();
		if (withTitle) {
			var start = height * 0.4;
			var fade = new Matrix();
			fade.createGradientBox(width, height - start, Math.PI / 2, 0, start);
			contrast.graphics.beginGradientFill(GradientType.LINEAR, [0x06030D, 0x06030D], [0.0, 0.56], [0, 255], fade);
			contrast.graphics.drawRect(0, start, width, height - start);
			contrast.graphics.endFill();
		}
		rule.graphics.clear();
		rule.graphics.beginFill(color);
		rule.graphics.drawRect(0, height - 2, width, 2);
		rule.graphics.endFill();
	}

	public function animateLogo(mode:Int, time:Float, strength:Float, color:Int) {
		if (mode == 0 && !animated) return;
		animated = mode != 0;
		if (projected && mode != 8) {
			logoGroup.transform.matrix = new Matrix();
			projected = false;
		}
		logoGroup.x = logoX;
		logoGroup.y = logoY;
		logoGroup.scaleX = logoGroup.scaleY = 1;
		logoGroup.alpha = 1;
		logoGroup.rotation = 0;
		shine.graphics.clear();
		var wave = Math.sin(time * 2.0);
		switch (mode) {
			case 1: logoGroup.scaleX = logoGroup.scaleY = 1 + wave * 0.035 * strength;
			case 2: logoGroup.y += 4 * wave * strength;
			case 3: logoGroup.alpha = 1 - (1 - wave) * 0.14 * strength;
			case 4: logoGroup.rotation = wave * 2.7 * strength;
			case 5: sweep(time / 2.8, 36, 0, color, color, 0.36 * strength);
			case 6:
				logoGroup.y -= (1 + wave) * strength;
				sweep(time / 3.4, 54, -0.28, color, 0xF7E8FF, 0.28 * strength);
			case 7:
				var trace = smooth((wave + 1) / 2);
				var y = logoH * 0.46;
				logoGroup.y -= trace * 2.4 * strength;
				shine.graphics.lineStyle(1, color, (0.26 + 0.38 * trace) * strength);
				shine.graphics.moveTo(-logoW * 0.36 * trace, y);
				shine.graphics.lineTo(logoW * 0.36 * trace, y);
				shine.graphics.lineStyle();
			case 8:
				logoGroup.transform.matrix = new Matrix(1 - Math.abs(wave) * 0.045 * strength,
					wave * 0.025 * strength, wave * 0.09 * strength, 1, logoX, logoY);
				projected = true;
			case 9:
				var glow = smooth((Math.cos(time * 1.35) + 1) / 2);
				logoGroup.x += wave * 2.8 * strength;
				logoGroup.alpha = 1 - (1 - glow) * 0.10 * strength;
				sweep(0.25 + glow * 0.24, 78, 0.38, color, 0xFFFFFF, 0.19 * strength);
			case 10:
				var beat = time / 3.1 - Math.floor(time / 3.1);
				var impulse = beat < 0.32 ? Math.pow(Math.sin(Math.PI * beat / 0.32), 2) : 0.0;
				logoGroup.scaleX = 1 + impulse * 0.038 * strength;
				logoGroup.scaleY = 1 - impulse * 0.064 * strength;
				var edge = logoW * (0.49 + impulse * 0.021);
				shine.graphics.lineStyle(1, color, impulse * strength * 0.6);
				for (side in [-1, 1]) {
					var x = edge * side;
					shine.graphics.moveTo(x, -logoH * 0.09);
					shine.graphics.lineTo(x, logoH * 0.09);
				}
				shine.graphics.lineStyle();
			default:
		}
	}

	function smooth(t:Float):Float { return t * t * (3 - 2 * t); }

	function sweep(time:Float, width:Float, angle:Float, color:Int, highlight:Int, a:Float) {
		var phase = time - Math.floor(time);
		if (phase >= 0.55) return;
		var lead = logoW * (phase / 0.55 - 0.5);
		var left = Math.max(-logoW / 2, lead - width / 2);
		var right = Math.min(logoW / 2, lead + width / 2);
		if (right <= left) return;
		sweepMatrix.createGradientBox(width, logoH, angle, lead - width / 2, -logoH / 2);
		shine.graphics.beginGradientFill(GradientType.LINEAR, [color, highlight, color],
			[0.0, a, 0.0], [0, 128, 255], sweepMatrix);
		shine.graphics.drawRect(left, -logoH / 2, right - left, logoH);
		shine.graphics.endFill();
	}

	function drawOutline(x:Float, y:Float, width:Float, height:Float, tint:Int) {
		var g = fallbackLogo.graphics;
		if (tint < 0) {
			var gradient = new Matrix();
			gradient.createGradientBox(width * 0.245, height, 0.4, x, y);
			g.beginGradientFill(GradientType.LINEAR, [0xA319FF, 0xF317AC, 0xFF7958], [1.0, 1.0, 1.0], [0, 130, 255], gradient);
		} else {
			g.beginFill(tint);
		}
		tracePaths(outline.initials, x, y, width, height);
		g.endFill();
		g.beginFill(0xFFFFFF);
		tracePaths(outline.word, x, y, width, height);
		g.endFill();
	}

	function tracePaths(paths:Array<Array<Int>>, x:Float, y:Float, width:Float, height:Float) {
		var g = fallbackLogo.graphics;
		var sx = width / 384, sy = height / 60;
		for (path in paths) {
			var left = x + path[0] * sx, top = y + path[1] * sy;
			g.moveTo(left, top);
			var i = 2;
			while (i + 1 < path.length) {
				g.lineTo(x + path[i] * sx, y + path[i + 1] * sy);
				i += 2;
			}
			g.lineTo(left, top);
		}
	}
}
