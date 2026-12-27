use glam::{Mat4, Vec2, Vec3, Vec4};

pub const DEFAULT_TARGET: Vec3 = Vec3::new(-3400.0, 0.0, -2100.0);
pub const DEFAULT_DISTANCE: f32 = 14500.0;
pub const MIN_DISTANCE: f32 = 120.0;
pub const MAX_DISTANCE: f32 = 26000.0;
pub const MIN_PITCH: f32 = 0.002; // 2D top-down
pub const MAX_PITCH: f32 = std::f32::consts::FRAC_PI_2 * 0.88; // ~79 deg manual limit
pub const TILT_START_DIST: f32 = 3400.0;
pub const TILT_FULL_DIST: f32 = 950.0;
pub const MAX_AUTO_PITCH: f32 = 0.80; // ~46 deg from vertical
pub const FOV_Y_DEG: f32 = 42.0;

/// Automatic 2D -> 3D pitch curve according to distance to target.
pub fn desired_auto_pitch(dist: f32, force_2d: bool) -> f32 {
    if force_2d {
        return MIN_PITCH;
    }
    let t = ((TILT_START_DIST - dist) / (TILT_START_DIST - TILT_FULL_DIST)).clamp(0.0, 1.0);
    let smooth = t * t * (3.0 - 2.0 * t);
    MIN_PITCH + smooth * MAX_AUTO_PITCH
}

fn normalize_angle(mut a: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    a = (a + std::f32::consts::PI).rem_euclid(tau) - std::f32::consts::PI;
    a
}

fn shortest_angle_diff(from: f32, to: f32) -> f32 {
    normalize_angle(to - from)
}

#[derive(Debug, Clone)]
struct FlyAnim {
    elapsed: f32,
    duration: f32,
    start_target: Vec3,
    end_target: Vec3,
    start_dist: f32,
    end_dist: f32,
    start_yaw: f32,
    end_yaw: f32,
    start_pitch: f32,
    end_pitch: f32,
}

#[derive(Debug, Clone, Copy)]
struct ZoomAnchor {
    screen_px: Vec2,
    world_ground: Vec3,
}

#[derive(Debug, Clone)]
pub struct Camera {
    pub target: Vec3,
    pub distance: f32,
    pub yaw: f32,   // radians around Y
    pub pitch: f32, // polar angle from +Y (0.002 = flat 2D, 0.80 = 3D)
    pub aspect: f32,
    pub viewport: Vec2,

    pub goal_target: Vec3,
    pub goal_distance: f32,
    pub goal_yaw: f32,
    pub goal_pitch: f32,

    pub force_2d: bool,
    pub manual_pitch: bool,
    /// Turned with two fingers: the flat view keeps that heading until centred or 2D/3D
    pub manual_yaw: bool,
    pub is_3d: bool,

    /// The user is holding the map with the mouse: follow it almost 1:1.
    pub dragging: bool,

    fly_anim: Option<FlyAnim>,
    zoom_anchor: Option<ZoomAnchor>,
}

impl Camera {
    /// Shrinks names and icons as the map gets small on screen, so they do not cover it.
    /// Uses the height too: in landscape the same distance shows the map much smaller.
    pub fn far_scale(&self, dpi: f32) -> f32 {
        let height_dp = (self.viewport.y / dpi.max(1.0)).max(1.0);
        let seen = self.distance * (900.0 / height_dp);
        (9000.0 / seen.max(1.0)).powf(0.55).clamp(0.5, 1.0)
    }

    pub fn new(width: u32, height: u32) -> Self {
        let w = width.max(1) as f32;
        let h = height.max(1) as f32;
        Self {
            target: DEFAULT_TARGET,
            distance: DEFAULT_DISTANCE,
            yaw: 0.0,
            pitch: MIN_PITCH,
            aspect: w / h,
            viewport: Vec2::new(w, h),
            goal_target: DEFAULT_TARGET,
            goal_distance: DEFAULT_DISTANCE,
            goal_yaw: 0.0,
            goal_pitch: MIN_PITCH,
            force_2d: false,
            manual_pitch: false,
            manual_yaw: false,
            is_3d: false,
            dragging: false,
            fly_anim: None,
            zoom_anchor: None,
        }
    }

    pub fn set_viewport(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.viewport = Vec2::new(width as f32, height as f32);
            self.aspect = self.viewport.x / self.viewport.y;
        }
    }

    pub fn eye_position(&self) -> Vec3 {
        Self::eye_from_params(self.target, self.distance, self.yaw, self.pitch)
    }

    fn eye_from_params(target: Vec3, distance: f32, yaw: f32, pitch: f32) -> Vec3 {
        let sin_p = pitch.sin();
        let cos_p = pitch.cos();
        target
            + Vec3::new(
                distance * sin_p * yaw.sin(),
                distance * cos_p,
                distance * sin_p * yaw.cos(),
            )
    }

    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_at_rh(self.eye_position(), self.target, Vec3::Y)
    }

    pub fn proj_matrix(&self) -> Mat4 {
        Self::proj_for_dist(self.distance, self.aspect)
    }

    fn proj_for_dist(distance: f32, aspect: f32) -> Mat4 {
        let near = (distance * 0.012).clamp(6.0, 200.0);
        let far = (distance * 4.5).max(45000.0);
        Mat4::perspective_rh(FOV_Y_DEG.to_radians(), aspect, near, far)
    }

    pub fn view_proj_matrix(&self) -> Mat4 {
        self.proj_matrix() * self.view_matrix()
    }

    fn vp_for_params(&self, target: Vec3, distance: f32, yaw: f32, pitch: f32) -> Mat4 {
        let eye = Self::eye_from_params(target, distance, yaw, pitch);
        let view = Mat4::look_at_rh(eye, target, Vec3::Y);
        let proj = Self::proj_for_dist(distance, self.aspect);
        proj * view
    }

    fn screen_to_ground_with_vp(&self, screen_px: Vec2, vp: Mat4) -> Option<Vec3> {
        let inv_vp = vp.inverse();
        let ndc_x = (screen_px.x / self.viewport.x) * 2.0 - 1.0;
        let ndc_y = 1.0 - (screen_px.y / self.viewport.y) * 2.0;

        let p_near = inv_vp * Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
        let p_far = inv_vp * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
        if p_near.w.abs() < 1e-6 || p_far.w.abs() < 1e-6 {
            return None;
        }
        let origin = p_near.truncate() / p_near.w;
        let far_pt = p_far.truncate() / p_far.w;
        let dir = (far_pt - origin).normalize();

        if dir.y.abs() < 1e-4 {
            return None;
        }
        let t = -origin.y / dir.y;
        if t <= 0.0 || t > 120000.0 {
            return None;
        }
        Some(origin + dir * t)
    }

    pub fn screen_to_ground(&self, screen_px: Vec2, use_goal: bool) -> Option<Vec3> {
        let vp = if use_goal {
            self.vp_for_params(
                self.goal_target,
                self.goal_distance,
                self.goal_yaw,
                self.goal_pitch,
            )
        } else {
            self.view_proj_matrix()
        };
        self.screen_to_ground_with_vp(screen_px, vp)
    }

    pub fn world_to_screen(&self, world: Vec3) -> Option<Vec2> {
        let clip = self.view_proj_matrix() * Vec4::new(world.x, world.y, world.z, 1.0);
        if clip.w <= 1e-4 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        if ndc.z < 0.0 || ndc.z > 1.0 {
            return None;
        }
        let sx = (ndc.x * 0.5 + 0.5) * self.viewport.x;
        let sy = (0.5 - ndc.y * 0.5) * self.viewport.y;
        Some(Vec2::new(sx, sy))
    }

    pub fn cancel_anim(&mut self) {
        self.fly_anim = None;
    }

    pub fn flying(&self) -> bool {
        self.fly_anim.is_some()
    }

    /// Seguir a alguien: solo se mueve el destino y la cámara llega con su propio suavizado.
    /// (Pisar `target` hacía que el suavizado tirara para el otro lado en cada cuadro.)
    pub fn follow(&mut self, pos: Vec3) {
        if self.fly_anim.is_none() {
            self.zoom_anchor = None;
            self.goal_target = Vec3::new(pos.x.clamp(-16000.0, 9000.0), 0.0, pos.z.clamp(-15000.0, 13000.0));
        }
    }

    /// Two-finger simultaneous pinch-zoom, midpoint pan, twist rotate, and tilt.
    pub fn touch_two_finger(
        &mut self,
        prev_mid: Vec2,
        curr_mid: Vec2,
        scale_ratio: f32,
        angle_delta: f32,
        tilt_delta_rad: f32,
    ) {
        self.fly_anim = None;
        self.zoom_anchor = None;

        // 1) World point under previous midpoint before applying zoom/rotate/tilt
        let anchor_world = self.screen_to_ground(prev_mid, true);

        // 2) Apply pinch zoom (ratio > 1 means fingers spread apart -> zoom in -> smaller distance)
        if scale_ratio > 0.25 && scale_ratio < 4.0 && (scale_ratio - 1.0).abs() > 1e-4 {
            self.goal_distance = (self.goal_distance / scale_ratio).clamp(MIN_DISTANCE, MAX_DISTANCE);
        }

        // 3) Apply twist rotation & manual tilt
        if angle_delta.abs() > 1e-5 {
            self.goal_yaw = normalize_angle(self.goal_yaw + angle_delta);
            self.manual_yaw = true;
        }
        if tilt_delta_rad.abs() > 1e-5 {
            self.manual_pitch = true;
            self.force_2d = false;
            self.goal_pitch = (self.goal_pitch + tilt_delta_rad).clamp(MIN_PITCH, MAX_PITCH);
            // Laid flat again from far away: zooming in goes back to 3D by itself
            if self.goal_pitch <= MIN_PITCH + 0.01 && desired_auto_pitch(self.goal_distance, false) < 0.02 {
                self.manual_pitch = false;
            }
        } else if !self.manual_pitch {
            self.goal_pitch = desired_auto_pitch(self.goal_distance, self.force_2d);
        }
        self.is_3d = self.goal_pitch > 0.15;

        // 4) Keep ground point locked under the new midpoint (handles both pan and pinch-centering!)
        let next_pitch = if self.manual_pitch {
            self.goal_pitch
        } else {
            desired_auto_pitch(self.goal_distance, self.force_2d)
        };
        if let Some(world_pt) = anchor_world {
            let vp_after = self.vp_for_params(
                self.goal_target,
                self.goal_distance,
                self.goal_yaw,
                next_pitch,
            );
            if let Some(p_after) = self.screen_to_ground_with_vp(curr_mid, vp_after) {
                let shift = world_pt - p_after;
                let max_step = self.goal_distance * 0.75;
                let clamped = if shift.length() > max_step {
                    shift.normalize() * max_step
                } else {
                    shift
                };
                self.goal_target.x = (self.goal_target.x + clamped.x).clamp(-16000.0, 9000.0);
                self.goal_target.z = (self.goal_target.z + clamped.z).clamp(-15000.0, 13000.0);
            }
        }
    }

    /// Pan on ground plane using ray-plane intersection.
    pub fn pan_drag(&mut self, prev_px: Vec2, curr_px: Vec2) {
        self.fly_anim = None;
        self.zoom_anchor = None;
        if let (Some(p0), Some(p1)) = (
            self.screen_to_ground(prev_px, true),
            self.screen_to_ground(curr_px, true),
        ) {
            let delta = p0 - p1;
            let max_step = self.goal_distance * 0.75;
            let clamped = if delta.length() > max_step {
                delta.normalize() * max_step
            } else {
                delta
            };
            self.goal_target.x = (self.goal_target.x + clamped.x).clamp(-16000.0, 9000.0);
            self.goal_target.z = (self.goal_target.z + clamped.z).clamp(-15000.0, 13000.0);
        } else {
            let dpx = curr_px - prev_px;
            let scale = self.goal_distance / self.viewport.y * 1.1;
            let right = Vec3::new(self.goal_yaw.cos(), 0.0, -self.goal_yaw.sin());
            let forward = Vec3::new(-self.goal_yaw.sin(), 0.0, -self.goal_yaw.cos());
            let shift = (-right * dpx.x + forward * dpx.y) * scale;
            self.goal_target.x = (self.goal_target.x + shift.x).clamp(-16000.0, 9000.0);
            self.goal_target.z = (self.goal_target.z + shift.z).clamp(-15000.0, 13000.0);
        }
    }

    /// Smooth keyboard pan (`WASD` / arrow keys) scaled by current camera distance.
    pub fn pan_wasd(&mut self, forward_in: f32, right_in: f32, dt: f32) -> bool {
        if forward_in.abs() < 1e-4 && right_in.abs() < 1e-4 {
            return false;
        }
        self.fly_anim = None;
        self.zoom_anchor = None;
        let speed = (self.goal_distance * 0.85).clamp(90.0, 14000.0);
        let right = Vec3::new(self.goal_yaw.cos(), 0.0, -self.goal_yaw.sin());
        let forward = Vec3::new(-self.goal_yaw.sin(), 0.0, -self.goal_yaw.cos());
        let mut dir = forward * forward_in + right * right_in;
        let len = dir.length();
        if len > 1.0 {
            dir /= len;
        }
        let step = dir * (speed * dt.clamp(0.0, 0.05));
        self.goal_target.x = (self.goal_target.x + step.x).clamp(-16000.0, 9000.0);
        self.goal_target.z = (self.goal_target.z + step.z).clamp(-15000.0, 13000.0);
        true
    }

    /// Manual orbit/tilt (right-mouse drag or Ctrl+drag): locks manual view until Space/C/fly_to.
    pub fn orbit_drag(&mut self, delta_px: Vec2) {
        self.fly_anim = None;
        self.zoom_anchor = None;
        self.manual_pitch = true;
        self.goal_yaw = normalize_angle(self.goal_yaw - delta_px.x * 0.0055);
        self.goal_pitch = (self.goal_pitch - delta_px.y * 0.0055).clamp(MIN_PITCH, MAX_PITCH);
        self.is_3d = self.goal_pitch > 0.15;
    }

    /// Zoom toward the cursor position on the ground plane while keeping the ground point
    /// anchored under the cursor even as pitch automatically tilts between 2D and 3D.
    pub fn zoom_at_cursor(&mut self, scroll_steps: f32, cursor_px: Vec2) {
        self.fly_anim = None;

        // Reuse existing anchor if user is continuing to scroll at the same cursor spot
        let anchor_world = match self.zoom_anchor {
            Some(a) if (a.screen_px - cursor_px).length_squared() < 4.0 => Some(a.world_ground),
            _ => self.screen_to_ground(cursor_px, false),
        };

        let factor = 0.86_f32.powf(scroll_steps);
        self.goal_distance = (self.goal_distance * factor).clamp(MIN_DISTANCE, MAX_DISTANCE);

        if let Some(world_pt) = anchor_world {
            self.zoom_anchor = Some(ZoomAnchor {
                screen_px: cursor_px,
                world_ground: world_pt,
            });
            // Also align goal_target immediately for the goal distance & goal pitch
            let next_pitch = if self.manual_pitch {
                self.goal_pitch
            } else {
                desired_auto_pitch(self.goal_distance, self.force_2d)
            };
            let vp_goal =
                self.vp_for_params(self.goal_target, self.goal_distance, self.goal_yaw, next_pitch);
            if let Some(p_after) = self.screen_to_ground_with_vp(cursor_px, vp_goal) {
                let shift = world_pt - p_after;
                self.goal_target.x = (self.goal_target.x + shift.x).clamp(-16000.0, 9000.0);
                self.goal_target.z = (self.goal_target.z + shift.z).clamp(-15000.0, 13000.0);
            }
        }
    }

    /// Smoothly fly camera to a world XZ position, distance, optional pitch, and yaw.
    pub fn fly_to(
        &mut self,
        target_world: Vec3,
        dist: f32,
        pitch_override: Option<f32>,
        yaw: f32,
        duration_secs: f32,
    ) {
        self.manual_pitch = false;
        self.manual_yaw = false;
        self.zoom_anchor = None;
        let end_dist = dist.clamp(MIN_DISTANCE, MAX_DISTANCE);
        let end_pitch = pitch_override
            .unwrap_or_else(|| desired_auto_pitch(end_dist, self.force_2d))
            .clamp(MIN_PITCH, MAX_PITCH);
        let end_target = Vec3::new(
            target_world.x.clamp(-16000.0, 9000.0),
            0.0,
            target_world.z.clamp(-15000.0, 13000.0),
        );
        let end_yaw = normalize_angle(yaw);

        self.goal_target = end_target;
        self.goal_distance = end_dist;
        self.goal_pitch = end_pitch;
        self.goal_yaw = end_yaw;

        self.fly_anim = Some(FlyAnim {
            elapsed: 0.0,
            duration: duration_secs.max(0.05),
            start_target: self.target,
            end_target,
            start_dist: self.distance,
            end_dist,
            start_yaw: normalize_angle(self.yaw),
            end_yaw,
            start_pitch: self.pitch,
            end_pitch,
        });
    }

    /// Spacebar behavior matching visor_gtavi.html:
    /// - If zoomed out (`dist >= 3400`): fly in smoothly to `1300` in 3D (`pitch = 0.80`).
    /// - If zoomed in: toggle `force_2d` (locks flat 2D or restores automatic 3D).
    pub fn toggle_2d_3d(&mut self) {
        if self.distance >= TILT_START_DIST {
            self.force_2d = false;
            self.manual_pitch = false;
            self.fly_to(self.target, 1300.0, Some(MAX_AUTO_PITCH), 0.0, 0.65);
            return;
        }
        self.force_2d = !self.force_2d;
        self.manual_pitch = false;
        let target_pitch = if self.force_2d {
            MIN_PITCH
        } else {
            desired_auto_pitch(self.distance, false)
        };
        let target_yaw = if self.force_2d { 0.0 } else { self.yaw };
        self.fly_to(self.target, self.distance, Some(target_pitch), target_yaw, 0.50);
    }

    /// Center map (C key): resets manual pitch & force_2d and flies back to full Leonida view.
    pub fn center(&mut self) {
        self.force_2d = false;
        self.manual_pitch = false;
        self.fly_to(DEFAULT_TARGET, DEFAULT_DISTANCE, Some(MIN_PITCH), 0.0, 0.68);
    }

    /// Smoothly fly to a POI world position in 3D.
    pub fn focus_world(&mut self, world_pos: Vec3, distance: f32) {
        self.force_2d = false;
        self.fly_to(
            Vec3::new(world_pos.x, 0.0, world_pos.z),
            distance,
            None,
            0.0,
            0.68,
        );
    }

    /// Direct pose override (used for benchmark & deterministic captures).
    pub fn set_exact(&mut self, target: Vec3, distance: f32, yaw: f32, pitch: f32) {
        self.fly_anim = None;
        self.zoom_anchor = None;
        self.target = target;
        self.goal_target = target;
        self.distance = distance.clamp(MIN_DISTANCE, MAX_DISTANCE);
        self.goal_distance = self.distance;
        self.yaw = normalize_angle(yaw);
        self.goal_yaw = self.yaw;
        self.pitch = pitch.clamp(MIN_PITCH, MAX_PITCH);
        self.goal_pitch = self.pitch;
        self.is_3d = self.pitch > 0.15;
    }

    /// Advances camera smoothing & animations using elapsed `dt` in seconds (framerate-independent).
    /// Returns `true` if another frame should be requested, `false` once completely settled.
    pub fn update(&mut self, dt: f32) -> bool {
        let dt = dt.clamp(0.0, 0.1);

        // 1) Active fly-to animation (Space, C, county jump, POI focus)
        if let Some(mut anim) = self.fly_anim.take() {
            anim.elapsed += dt;
            let raw_t = (anim.elapsed / anim.duration).clamp(0.0, 1.0);
            // Smooth cubic ease-in-out
            let u = if raw_t < 0.5 {
                4.0 * raw_t * raw_t * raw_t
            } else {
                1.0 - (-2.0 * raw_t + 2.0).powi(3) * 0.5
            };

            self.target = anim.start_target.lerp(anim.end_target, u);
            self.distance = anim.start_dist + (anim.end_dist - anim.start_dist) * u;
            self.pitch = anim.start_pitch + (anim.end_pitch - anim.start_pitch) * u;
            let dyaw = shortest_angle_diff(anim.start_yaw, anim.end_yaw);
            self.yaw = normalize_angle(anim.start_yaw + dyaw * u);
            self.is_3d = self.pitch > 0.15;

            if raw_t < 1.0 {
                self.fly_anim = Some(anim);
                return true;
            } else {
                self.target = anim.end_target;
                self.goal_target = anim.end_target;
                self.distance = anim.end_dist;
                self.goal_distance = anim.end_dist;
                self.pitch = anim.end_pitch;
                self.goal_pitch = anim.end_pitch;
                self.yaw = anim.end_yaw;
                self.goal_yaw = anim.end_yaw;
                self.is_3d = self.pitch > 0.15;
                // Keep drawing: the smoothing below settles any leftover tilt right away,
                // instead of leaving it for the next mouse move
                return true;
            }
        }

        // 2) Framerate-independent damping (matches 60 FPS feel at any framerate)
        let alpha_move = 1.0 - (-12.0 * dt).exp();
        let alpha_drag = if self.dragging {
            1.0 - (-45.0 * dt).exp()
        } else {
            alpha_move
        };
        // 14% per frame at 60 FPS -> retain 0.86^(dt*60)
        let alpha_pitch = 1.0 - 0.86_f32.powf(dt * 60.0);
        // 12% per frame at 60 FPS -> retain 0.88^(dt*60) when returning to North in 2D
        let yaw_retain = 0.88_f32.powf(dt * 60.0);

        self.distance += (self.goal_distance - self.distance) * alpha_move;

        // Automatic pitch & north-return unless user manually tilted/rotated with RMB
        if !self.manual_pitch {
            let target_pitch = desired_auto_pitch(self.distance, self.force_2d);
            self.goal_pitch = target_pitch;
            if (self.pitch - target_pitch).abs() > 0.0005 {
                self.pitch += (target_pitch - self.pitch) * alpha_pitch;
            } else {
                self.pitch = target_pitch;
            }
            if target_pitch >= 0.02 || self.manual_yaw {
                let dyaw = shortest_angle_diff(self.yaw, self.goal_yaw);
                self.yaw = normalize_angle(self.yaw + dyaw * alpha_drag);
            } else {
                self.yaw = normalize_angle(self.yaw);
                if self.yaw.abs() > 0.001 {
                    self.yaw *= yaw_retain;
                    self.goal_yaw = self.yaw;
                } else {
                    self.yaw = 0.0;
                    self.goal_yaw = 0.0;
                }
            }
        } else {
            self.pitch += (self.goal_pitch - self.pitch) * alpha_drag;
            let dyaw = shortest_angle_diff(self.yaw, self.goal_yaw);
            self.yaw = normalize_angle(self.yaw + dyaw * alpha_drag);
        }

        // Keep ground point locked under cursor during zoom + automatic tilt!
        if let Some(anchor) = self.zoom_anchor {
            let vp_now = self.vp_for_params(self.target, self.distance, self.yaw, self.pitch);
            if let Some(p_now) = self.screen_to_ground_with_vp(anchor.screen_px, vp_now) {
                let shift = anchor.world_ground - p_now;
                let max_step = self.distance * 0.5;
                let clamped = if shift.length() > max_step {
                    shift.normalize() * max_step
                } else {
                    shift
                };
                self.target.x = (self.target.x + clamped.x).clamp(-16000.0, 9000.0);
                self.target.z = (self.target.z + clamped.z).clamp(-15000.0, 13000.0);
                self.goal_target = self.target;
            }
        } else {
            self.target = self.target.lerp(self.goal_target, alpha_drag);
        }

        let target_pitch_final = if self.manual_pitch {
            self.goal_pitch
        } else {
            desired_auto_pitch(self.goal_distance, self.force_2d)
        };
        let north = !self.manual_pitch && !self.manual_yaw && target_pitch_final < 0.02;
        let yaw_settling = if north {
            self.yaw.abs() > 0.001
        } else {
            shortest_angle_diff(self.yaw, self.goal_yaw).abs() > 1e-4
        };

        // De cerca, el último salto tiene que ser de menos de un píxel
        let near = (self.distance / 1500.0).min(1.0);
        let still_moving = (self.goal_target - self.target).length_squared() > 0.05 * near * near
            || (self.goal_distance - self.distance).abs() > 0.15
            || (target_pitch_final - self.pitch).abs() > 0.0005
            || yaw_settling;

        if !still_moving {
            self.target = self.goal_target;
            self.distance = self.goal_distance;
            self.pitch = target_pitch_final;
            if north {
                self.yaw = 0.0;
                self.goal_yaw = 0.0;
            } else {
                self.yaw = self.goal_yaw;
            }
            self.zoom_anchor = None;
        }

        self.is_3d = self.pitch > 0.15;
        still_moving
    }
}

/// Six frustum planes extracted from a `wgpu` (z in [0, 1]) View-Projection matrix.
#[derive(Debug, Clone, Copy)]
pub struct Frustum {
    planes: [Vec4; 6],
}

impl Frustum {
    pub fn from_view_proj(vp: Mat4) -> Self {
        let r0 = vp.row(0);
        let r1 = vp.row(1);
        let r2 = vp.row(2);
        let r3 = vp.row(3);

        let mut planes = [
            r3 + r0, // Left
            r3 - r0, // Right
            r3 + r1, // Bottom
            r3 - r1, // Top
            r2,      // Near (z >= 0)
            r3 - r2, // Far  (z <= w)
        ];
        for p in &mut planes {
            let len = p.truncate().length();
            if len > 1e-6 {
                *p /= len;
            }
        }
        Self { planes }
    }

    pub fn intersects_aabb(&self, min: Vec3, max: Vec3) -> bool {
        for plane in &self.planes {
            let px = if plane.x >= 0.0 { max.x } else { min.x };
            let py = if plane.y >= 0.0 { max.y } else { min.y };
            let pz = if plane.z >= 0.0 { max.z } else { min.z };
            if plane.x * px + plane.y * py + plane.z * pz + plane.w < 0.0 {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_pitch_curve_matches_spec() {
        // Above 3400m -> pure 2D (0.002 rad)
        assert!((desired_auto_pitch(5000.0, false) - MIN_PITCH).abs() < 1e-6);
        assert!((desired_auto_pitch(3400.0, false) - MIN_PITCH).abs() < 1e-6);

        // At 950m and below -> full 3D (0.002 + 0.80 = 0.802 rad)
        assert!((desired_auto_pitch(950.0, false) - (MIN_PITCH + MAX_AUTO_PITCH)).abs() < 1e-6);
        assert!((desired_auto_pitch(400.0, false) - (MIN_PITCH + MAX_AUTO_PITCH)).abs() < 1e-6);

        // Monotonic smoothstep at intermediate distances
        let p2500 = desired_auto_pitch(2500.0, false);
        let p1500 = desired_auto_pitch(1500.0, false);
        assert!(p2500 > MIN_PITCH && p2500 < p1500);
        assert!(p1500 < MIN_PITCH + MAX_AUTO_PITCH);

        // Midpoint (2175m) should be exact 0.5 of MAX_AUTO_PITCH
        let p_mid = desired_auto_pitch(2175.0, false);
        assert!((p_mid - (MIN_PITCH + 0.5 * MAX_AUTO_PITCH)).abs() < 1e-5);

        // force_2d overrides any distance
        assert!((desired_auto_pitch(950.0, true) - MIN_PITCH).abs() < 1e-6);
    }

    #[test]
    fn time_based_tilt_is_framerate_independent() {
        let mut cam60 = Camera::new(1600, 900);
        cam60.set_exact(DEFAULT_TARGET, 950.0, 0.0, MIN_PITCH);
        for _ in 0..30 {
            cam60.update(1.0 / 60.0);
        }

        let mut cam240 = Camera::new(1600, 900);
        cam240.set_exact(DEFAULT_TARGET, 950.0, 0.0, MIN_PITCH);
        for _ in 0..120 {
            cam240.update(1.0 / 240.0);
        }

        // Same elapsed time (0.5 s) produces the same pitch regardless of 60 vs 240 FPS
        assert!((cam60.pitch - cam240.pitch).abs() < 0.005);
    }

    #[test]
    fn manual_pitch_is_respected_during_zoom_until_space_or_center() {
        let mut cam = Camera::new(1600, 900);
        cam.set_exact(DEFAULT_TARGET, 2000.0, 0.4, 0.5);
        cam.orbit_drag(Vec2::new(10.0, -5.0));
        assert!(cam.manual_pitch);

        let manual_p = cam.goal_pitch;
        cam.zoom_at_cursor(-3.0, Vec2::new(800.0, 450.0));
        assert!(cam.manual_pitch);
        assert!((cam.goal_pitch - manual_p).abs() < 1e-5);

        // Space resets manual_pitch
        cam.toggle_2d_3d();
        assert!(!cam.manual_pitch);
    }

    #[test]
    fn space_from_far_flies_to_1300_3d() {
        let mut cam = Camera::new(1600, 900);
        cam.set_exact(DEFAULT_TARGET, 5000.0, 0.0, MIN_PITCH);
        cam.toggle_2d_3d();
        assert!((cam.goal_distance - 1300.0).abs() < 1e-3);
        assert!((cam.goal_pitch - MAX_AUTO_PITCH).abs() < 1e-5);
        assert!(!cam.force_2d);
    }

    #[test]
    fn cursor_ground_point_stays_anchored_during_zoom_and_tilt() {
        let mut cam = Camera::new(1600, 900);
        cam.set_exact(Vec3::new(1350.0, 0.0, -700.0), 3200.0, 0.0, MIN_PITCH);
        let cursor = Vec2::new(1050.0, 320.0);
        let p_initial = cam.screen_to_ground(cursor, false).unwrap();

        cam.zoom_at_cursor(4.0, cursor);
        for _ in 0..90 {
            cam.update(1.0 / 60.0);
        }
        let p_final = cam.screen_to_ground(cursor, false).unwrap();
        assert!((p_initial - p_final).length() < 15.0);
        // Should also have settled completely so idle stops redrawing
        assert!(!cam.update(1.0 / 60.0));
    }
}
