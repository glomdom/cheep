use rand::Rng;
use raylib::prelude::*;
use std::{
    env,
    fs::File,
    io::{BufReader, Read},
    process::exit,
};

const WINDOW_WIDTH: i32 = 640;
const WINDOW_HEIGHT: i32 = 320;

const SCREEN_WIDTH: usize = 64;
const SCREEN_HEIGHT: usize = 32;

const PIXEL_WIDTH: i32 = WINDOW_WIDTH / SCREEN_WIDTH as i32;
const PIXEL_HEIGHT: i32 = WINDOW_HEIGHT / SCREEN_HEIGHT as i32;

const SCREEN_PIXEL_COUNT: usize = SCREEN_WIDTH * SCREEN_HEIGHT;

const FONT_SET: [u8; 80] = [
    0xF0, 0x90, 0x90, 0x90, 0xF0, // 0
    0x20, 0x60, 0x20, 0x20, 0x70, // 1
    0xF0, 0x10, 0xF0, 0x80, 0xF0, // 2
    0xF0, 0x10, 0xF0, 0x10, 0xF0, // 3
    0x90, 0x90, 0xF0, 0x10, 0x10, // 4
    0xF0, 0x80, 0xF0, 0x10, 0xF0, // 5
    0xF0, 0x80, 0xF0, 0x90, 0xF0, // 6
    0xF0, 0x10, 0x20, 0x40, 0x40, // 7
    0xF0, 0x90, 0xF0, 0x90, 0xF0, // 8
    0xF0, 0x90, 0xF0, 0x10, 0xF0, // 9
    0xF0, 0x90, 0xF0, 0x90, 0x90, // A
    0xE0, 0x90, 0xE0, 0x90, 0xE0, // B
    0xF0, 0x80, 0x80, 0x80, 0xF0, // C
    0xE0, 0x90, 0x90, 0x90, 0xE0, // D
    0xF0, 0x80, 0xF0, 0x80, 0xF0, // E
    0xF0, 0x80, 0xF0, 0x80, 0x80, // F
];

const KEY_MAP: [KeyboardKey; 16] = [
    KeyboardKey::KEY_X,     // 0
    KeyboardKey::KEY_ONE,   // 1
    KeyboardKey::KEY_TWO,   // 2
    KeyboardKey::KEY_THREE, // 3
    KeyboardKey::KEY_Q,     // 4
    KeyboardKey::KEY_W,     // 5
    KeyboardKey::KEY_E,     // 6
    KeyboardKey::KEY_A,     // 7
    KeyboardKey::KEY_S,     // 8
    KeyboardKey::KEY_D,     // 9
    KeyboardKey::KEY_Z,     // A
    KeyboardKey::KEY_C,     // B
    KeyboardKey::KEY_FOUR,  // C
    KeyboardKey::KEY_R,     // D
    KeyboardKey::KEY_F,     // E
    KeyboardKey::KEY_V,     // F
];

fn main() -> anyhow::Result<()> {
    let args = env::args().collect::<Vec<_>>();
    if args.len() < 2 {
        println!("Usage: cheep <path to rom>");
        exit(1);
    }

    let reader = File::open(&args[1])?;
    let mut buf_reader = BufReader::new(reader);

    let (mut rl, thread) = raylib::init()
        .size(WINDOW_WIDTH, WINDOW_HEIGHT)
        .title("cheep")
        .build();

    rl.set_target_fps(60);

    let audio = RaylibAudio::init_audio_device()?;

    // TODO: procedurally generate this instead of loading it
    let beep = audio.new_sound("res/beep.wav")?;

    let cycles_per_frame = 10; // ( cycles * frames ) cycles per frame

    let mut memory: [u8; 4096] = [0; 4096];
    let mut vram: [bool; SCREEN_PIXEL_COUNT] = [false; SCREEN_PIXEL_COUNT];
    let mut registers: [u8; 16] = [0; 16];
    let mut keypad: [bool; 16] = [false; 16];
    let mut address_register: u16 = 0x0000;
    let mut pc = 0x200;
    let mut has_jumped;

    let mut sound_timer: u8 = 0;
    let mut delay_timer: u8 = 0;

    let mut stack: Vec<u16> = vec![];

    // font size is 80, 0x050(80) + 0x050(80) = 0x0A0(160)
    memory[0x050..0x0A0].copy_from_slice(&FONT_SET);

    println!("INFO: CHEEP: Loaded font to memory successfully");

    let mut program = Vec::new();
    buf_reader.read_to_end(&mut program)?;
    load_program_to_mem(program, &mut memory, 0x200);

    println!("INFO: CHEEP: Loaded program to memory successfully");

    while !rl.window_should_close() {
        for i in 0..16 {
            keypad[i] = rl.is_key_down(KEY_MAP[i]);
        }

        for _ in 0..cycles_per_frame {
            let opcode = ((memory[pc] as u16) << 8) | memory[pc + 1] as u16;
            has_jumped = false;

            match opcode & 0xF000 {
                0x0000 => {
                    let inner = opcode & 0x00FF;

                    match inner {
                        0x00E0 => {
                            vram = [false; SCREEN_PIXEL_COUNT];
                        }

                        0x00EE => match stack.pop() {
                            Some(return_addr) => {
                                pc = return_addr as usize;
                                has_jumped = true;
                            }

                            None => panic!("Stack underflow: specific return address not found"),
                        },

                        _ => panic!(
                            "unknown inner `0x{:04X}` for opcode `0x{:04X}`",
                            inner, opcode
                        ),
                    }
                }

                0x1000 => {
                    let jmp_addr = opcode & 0x0FFF;
                    pc = jmp_addr as usize;
                    has_jumped = true;
                }

                0x2000 => {
                    let start_addr = opcode & 0x0FFF;

                    stack.push((pc + 2) as u16);
                    pc = start_addr as usize;
                    has_jumped = true;
                }

                0x3000 => {
                    let x = ((opcode & 0x0F00) >> 8) as usize;
                    let nn = (opcode & 0x00FF) as u8;

                    if registers[x] == nn {
                        pc += 2;
                    }
                }

                0x4000 => {
                    let x = ((opcode & 0x0F00) >> 8) as usize;
                    let nn = (opcode & 0x00FF) as u8;

                    if registers[x] != nn {
                        pc += 2;
                    }
                }

                0x5000 => {
                    let x = ((opcode & 0x0F00) >> 8) as usize;
                    let y = ((opcode & 0x00F0) >> 4) as usize;

                    if registers[x] == registers[y] {
                        pc += 2;
                    }
                }

                0x6000 => {
                    let reg = ((opcode & 0x0F00) >> 8) as usize;
                    let val = (opcode & 0x00FF) as u8;

                    registers[reg] = val;
                }

                0x7000 => {
                    let val = (opcode & 0x00FF) as u8;
                    let reg = ((opcode & 0x0F00) >> 8) as usize;

                    registers[reg] += val;
                }

                0x8000 => {
                    let inner = opcode & 0x000F;
                    let x = ((opcode & 0x0F00) >> 8) as usize;
                    let y = ((opcode & 0x00F0) >> 4) as usize;

                    match inner {
                        0x0 => registers[x] = registers[y],
                        0x1 => registers[x] |= registers[y],
                        0x2 => registers[x] &= registers[y],
                        0x3 => registers[x] ^= registers[y],
                        0x4 => {
                            let (res, overflow) = registers[x].overflowing_add(registers[y]);
                            registers[x] = res;
                            registers[0xF] = if overflow { 1 } else { 0 };
                        }

                        0x5 => {
                            let not_borrow = registers[x] >= registers[y];
                            registers[x] = registers[x].wrapping_sub(registers[y]);
                            registers[0xF] = if not_borrow { 1 } else { 0 };
                        }

                        0x6 => {
                            let lsb = registers[x] & 1;
                            registers[x] >>= 1;
                            registers[0xF] = lsb;
                        }

                        0x7 => {
                            let not_borrow = registers[y] >= registers[x];
                            registers[x] = registers[y].wrapping_sub(registers[x]);
                            registers[0xF] = if not_borrow { 1 } else { 0 };
                        }

                        0xE => {
                            let msb = (registers[x] >> 7) & 1;
                            registers[x] <<= 1;
                            registers[0xF] = msb;
                        }

                        _ => panic!("Unknown 8xyN opcode"),
                    }
                }

                0x9000 => {
                    let x = ((opcode & 0x0F00) >> 8) as usize;
                    let y = ((opcode & 0x00F0) >> 4) as usize;

                    if registers[x] != registers[y] {
                        pc += 2;
                    }
                }

                0xA000 => {
                    let addr = opcode & 0x0FFF;
                    address_register = addr;
                }

                0xB000 => {
                    let x = ((opcode >> 8) & 0x0F) as usize;

                    let addr = (opcode & 0x0FFF) + registers[x] as u16;
                    pc = addr as usize;
                }

                0xC000 => {
                    let x_reg = ((opcode & 0x0F00) >> 8) as usize;
                    let mask = (opcode & 0x00FF) as u8;
                    let random_byte: u8 = rand::rng().random();

                    registers[x_reg] = random_byte & mask;
                }

                0xD000 => {
                    let x_reg = ((opcode & 0x0F00) >> 8) as usize;
                    let y_reg = ((opcode & 0x00F0) >> 4) as usize;
                    let len = opcode & 0x000F;

                    let x_coord = (registers[x_reg] as usize) % SCREEN_WIDTH;
                    let y_coord = (registers[y_reg] as usize) % SCREEN_HEIGHT;

                    registers[0xF] = 0;

                    for byte_index in 0..len {
                        let pixel_byte = memory[address_register as usize + byte_index as usize];

                        for bit_index in 0..8 {
                            let bit = (pixel_byte >> (7 - bit_index)) & 1;

                            if bit == 1 {
                                let screen_x = x_coord + bit_index;
                                let screen_y = y_coord + byte_index as usize;

                                if screen_x < SCREEN_WIDTH && screen_y < SCREEN_HEIGHT {
                                    let idx = (screen_y * SCREEN_WIDTH + screen_x) as usize;

                                    if vram[idx] {
                                        vram[idx] = false;
                                        registers[0xF] = 1;
                                    } else {
                                        vram[idx] = true;
                                    }
                                }
                            }
                        }
                    }
                }

                0xE000 => {
                    let inner = opcode & 0x00FF;
                    let x = ((opcode & 0x0F00) >> 8) as usize;
                    let key_index = registers[x] as usize;

                    match inner {
                        0x009E => {
                            if keypad[key_index] {
                                pc += 2;
                            }
                        }

                        0x00A1 => {
                            if !keypad[key_index] {
                                pc += 2;
                            }
                        }

                        _ => panic!(
                            "unknown inner `0x{:04X}` for opcode `0x{:04X}`",
                            inner, opcode
                        ),
                    }
                }

                0xF000 => {
                    let inner = opcode & 0x00FF;
                    let x = ((opcode & 0x0F00) >> 8) as usize;

                    match inner {
                        0x0007 => {
                            registers[x] = delay_timer;
                        }

                        0x000A => {
                            let x_reg = ((opcode & 0x0F00) >> 8) as usize;
                            let mut key_pressed = false;

                            for i in 0..16 {
                                if keypad[i] {
                                    registers[x_reg] = i as u8;
                                    key_pressed = true;

                                    break;
                                }
                            }

                            if !key_pressed {
                                pc -= 2;
                            }
                        }

                        0x0015 => {
                            delay_timer = registers[x];
                        }

                        0x0018 => {
                            sound_timer = registers[x];
                        }

                        0x001E => {
                            address_register += registers[x] as u16;
                        }

                        0x0029 => {
                            let digit = registers[x];

                            address_register = 0x050 + (digit as u16 * 5);
                        }

                        0x0033 => {
                            let x_reg = ((opcode & 0x0F00) >> 8) as usize;
                            let value = registers[x_reg];
                            let i = address_register as usize;

                            memory[i] = value / 100;
                            memory[i + 1] = (value / 10) % 10;
                            memory[i + 2] = value % 10;
                        }

                        0x0055 => {
                            let upper_range = (opcode & 0x0F00) >> 8;

                            for reg_idx in 0..=upper_range {
                                memory[(address_register + reg_idx) as usize] =
                                    registers[reg_idx as usize];
                            }

                            address_register += upper_range + 1;
                        }

                        0x0065 => {
                            let upper_range = (opcode & 0x0F00) >> 8;

                            for reg_idx in 0..=upper_range {
                                registers[reg_idx as usize] =
                                    memory[(address_register + reg_idx) as usize];
                            }

                            address_register += upper_range + 1;
                        }

                        _ => panic!(
                            "unknown inner `0x{:04X}` for opcode `0x{:04X}`",
                            inner, opcode
                        ),
                    }
                }

                _ => panic!("Unknown opcode: 0x{:04X}", opcode),
            }

            if !has_jumped {
                pc += 2;
            }
        }

        if delay_timer > 0 {
            delay_timer -= 1;
        }

        if sound_timer > 0 {
            sound_timer -= 1;
        }

        if sound_timer > 0 {
            if !beep.is_playing() {
                beep.play();
            }
        } else {
            if beep.is_playing() {
                beep.stop();
            }
        }

        {
            let mut d = rl.begin_drawing(&thread);
            d.clear_background(Color::BLACK);

            #[cfg(debug_assertions)]
            {
                d.draw_fps(10, 10);
            }

            for y in 0..SCREEN_HEIGHT {
                for x in 0..SCREEN_WIDTH {
                    if vram[y * SCREEN_WIDTH + x] {
                        d.draw_rectangle(
                            (x as i32) * PIXEL_WIDTH,
                            (y as i32) * PIXEL_HEIGHT,
                            PIXEL_WIDTH,
                            PIXEL_HEIGHT,
                            Color::WHITE,
                        );
                    }
                }
            }
        }
    }

    Ok(())
}

fn load_program_to_mem(program: Vec<u8>, memory: &mut [u8], start_addr: usize) {
    let end = start_addr + program.len();

    memory[start_addr..end].copy_from_slice(&program);
}
