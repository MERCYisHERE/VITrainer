import flash.display.Shape;
import flash.geom.Rectangle;

class MenuMotion extends Shape {
	public var background = 0;
	public var speed = 100.0;
	public var origin = 1;
	public var color = 0;
	public var density = 45.0;
	public var opacity = 40.0;
	public var auroraRows = 1;
	var elapsed = 0.0;
	var selectionAt = -10.0;
	var previousRow = -1;
	var clipWidth = 0.0;
	var clipHeight = 0.0;

	public static function palette(index:Int, accent:Int):Int {
		return switch (index) {
			case 1: 0xF6F8FF;
			case 2: 0x80DEFF;
			case 3: 0xAF90FF;
			case 4: 0xFFD28B;
			case 5: 0x84FFD1;
			case 6: 0xFF8C8C;
			default: accent;
		}
	}

	public function new() { super(); }

	function fraction(x:Float):Float { return x - Math.floor(x); }

	public function update(dt:Float, w:Float, h:Float, banner:Float, rowY:Float, row:Int, accent:Int, footerBottom:Float, rowHeight:Float) {
		graphics.clear();
		if (background == 0 || w <= 0 || h <= 0) return;
		elapsed += dt * speed / 100;
		if (row != previousRow) {
			selectionAt = elapsed;
			previousRow = row;
		}
		var bottom = background == 8 ? Math.min(h, footerBottom) : h;
		var start = background == 8 ? Math.max(banner, bottom - rowHeight * auroraRows)
			: origin == 1 ? banner : origin == 2 ? Math.max(0, rowY) : 0;
		var height = bottom - start;
		if (height < 1) return;
		if (clipWidth != w || clipHeight != h) {
			clipWidth = w;
			clipHeight = h;
			scrollRect = new Rectangle(0, 0, w, h);
		}
		var tint = palette(color, accent);
		var a = opacity / 100;
		var count = 5 + Std.int(density * 0.34);
		var response = Math.max(0, 1 - (elapsed - selectionAt) * 2.4);
		if (background == 8) {
			aurora(w, start, height, tint, a);
			return;
		}
		if (background == 10) {
			ripples(w, start, height, rowY, tint, a);
			return;
		}
		var lastX = 0.0, lastY = start;
		for (i in 0...count) {
			var offset = fraction(i * 0.61803399);
			var jitter = fraction(i * 0.381966 + 0.37);
			var phase = fraction(offset + elapsed * (0.10 + jitter * 0.10));
			var px = w * jitter;
			var py = start + phase * height;
			var edge = Math.min(1, Math.min(phase * 10, (1 - phase) * 10));
			switch (background) {
				case 1:
					phase = fraction((i + 0.5) / count + elapsed * 0.14);
					px = 6 + Math.max(0, w - 12) * fraction(i * 0.754877666 + 0.37)
						+ Math.sin(elapsed + i * 0.76) * 4;
					py = start + phase * height;
					edge = Math.min(1, Math.min(phase * 10, (1 - phase) * 10));
					dot(px, py, 0.8 + offset * 2, tint, edge * a * (0.35 + offset * 0.65));
				case 2:
					var kick = Math.max(0, 1 - Math.abs(py - rowY) / 80) * response;
					px += Math.sin(elapsed * 0.8 + i) * (9 + kick * 30);
					var size = 3 + offset * 6 + 7 * kick;
					var angle = offset * 6.28 + elapsed * 0.6;
					graphics.lineStyle(1, tint, edge * a * (0.4 + 0.6 * kick));
					for (n in 0...4) {
						var x = px + Math.cos(angle + n * 2.0944) * size;
						var y = py + Math.sin(angle + n * 2.0944) * size;
						if (n == 0) graphics.moveTo(x, y); else graphics.lineTo(x, y);
					}
					graphics.lineStyle();
				case 3:
					px = fraction(offset + elapsed * (0.12 + jitter * 0.6)) * w;
					py = start + height * jitter;
					if (Math.abs(py - rowY) < 18) {
						px += Math.sin(i + elapsed * 3) * response * 55;
						py += (py < rowY ? -15 : 15) * response;
					}
					graphics.beginFill(tint, a * (0.22 + offset * 0.6));
					graphics.drawRect(px, py, 6 + offset * 36, i % 5 == 0 ? 2 : 1);
					graphics.endFill();
				case 4:
					px += Math.sin(elapsed * 1.4 + i) * (10 + offset * 18);
					py = start + (1 - phase) * height;
					dot(px, py, 3.5 + offset * 3.5, tint, edge * a * 0.2);
					dot(px, py, 0.75 + offset * 1.3, tint, edge * a * 0.74);
				case 5:
					px = (i % 7 + 1) * w / 8 + Math.sin(elapsed + i * 0.6) * 7;
					py = start + fraction(Std.int(i / 7) * 0.235 + elapsed * 0.105 + 0.035) * height;
					var pulse = (1 + Math.sin(elapsed * 2 - i * 0.75)) * 0.5;
					dot(px, py, 0.85 + pulse * 2, tint, a * (0.18 + pulse * 0.55));
				case 6:
					// Longer streaks move faster, with a faint reflection at their front.
					var rain = fraction(offset + elapsed * (0.32 + jitter * 0.45));
					py = start + rain * height;
					px = fraction(jitter - rain * 0.16) * w;
					var length = 12 + offset * 33;
					line(px + length * 0.28, Math.max(start, py - length), px, py, tint, a * (0.16 + offset * 0.34));
					dot(px, py, 1.0, tint, a * offset);
				case 7:
					var y = start + (i + 1) * height / (count + 1);
					var progress = fraction(elapsed * (0.12 + offset * 0.16) + offset);
					var elbow = w * (0.20 + jitter * 0.60);
					var branch = Math.min(start + height - 1, y + 5 + 13 * jitter);
					graphics.lineStyle(1, tint, a * (0.12 + response * (1 - Math.min(1, Math.abs(y - rowY) / 80)) * 0.4));
					graphics.moveTo(0, y);
					graphics.lineTo(elbow, y);
					graphics.lineTo(elbow, branch);
					graphics.lineTo(w, branch);
					graphics.lineStyle();
					var signal = progress * w;
					dot(signal, signal < elbow ? y : branch, 1.1 + offset * 1.2, tint, a * 0.7);
				case 9:
					px = w * (0.06 + 0.88 * jitter) + 7 * Math.sin(elapsed * 0.35 + i);
					py = start + height * (0.07 + 0.86 * offset) + 3 * Math.sin(elapsed * 0.4 + i);
					var distance = Math.abs(px - lastX) + Math.abs(py - lastY);
					if (i > 0 && distance < 145) line(lastX, lastY, px, py, tint, a * 0.38 * (1 - distance / 145));
					dot(px, py, 0.8 + 1.2 * offset, tint, a * (0.45 + 0.45 * Math.pow(Math.sin(elapsed * 0.9 + i), 2)));
					lastX = px;
					lastY = py;
			}
		}
	}

	function line(x1:Float, y1:Float, x2:Float, y2:Float, tint:Int, a:Float) {
		graphics.lineStyle(1, tint, a);
		graphics.moveTo(x1, y1);
		graphics.lineTo(x2, y2);
		graphics.lineStyle();
	}

	function aurora(w:Float, start:Float, height:Float, tint:Int, a:Float) {
		var ribbons = 3 + Std.int(density / 20);
		for (i in 0...ribbons) {
			var center = start + height * (0.26 + 0.44 * i / (ribbons - 1));
			var span = height * 0.11;
			var phase = elapsed * 0.8 + i * 0.47;
			graphics.lineStyle(3 + i * 0.28, tint, a * (0.11 + 0.15 * (1 - i / ribbons)));
			for (p in 0...15) {
				var x = p / 14;
				var y = center + span * (Math.sin(x * 6 + phase) + 0.35 * Math.sin(x * 13 - phase));
				if (p == 0) graphics.moveTo(x * w, y); else graphics.lineTo(x * w, y);
			}
			graphics.lineStyle();
		}
	}

	function ripples(w:Float, start:Float, height:Float, rowY:Float, tint:Int, a:Float) {
		var rings = 2 + Std.int(density / 18);
		var center = Math.max(start, Math.min(start + height, rowY));
		var age = elapsed - selectionAt;
		for (i in 0...rings) {
			var phase = fraction(elapsed * 0.26 + i / rings);
			var impact = age - i * 0.10;
			if (impact >= 0 && impact < 1.1) phase = impact / 1.1;
			var diameter = 8 + phase * w * 1.35;
			graphics.lineStyle(1 + (1 - phase) * 1.2, tint, a * 0.68 * (1 - phase) * Math.min(1, phase * 12));
			graphics.drawEllipse((w - diameter) / 2, center - diameter * 0.16, diameter, diameter * 0.32);
			graphics.lineStyle();
		}
	}

	function dot(x:Float, y:Float, r:Float, tint:Int, alpha:Float) {
		graphics.beginFill(tint, alpha);
		graphics.drawCircle(x, y, r);
		graphics.endFill();
	}
}
