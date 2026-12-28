use silmaril_render::{Download, Gpu, graphics_cards};

use crate::support::gpu::{open_gpu, share_driver};
use crate::support::shots::pattern;
use crate::support::transfer::upload;

#[test]
fn a_graphics_card_is_opened_by_a_part_of_its_name() -> anyhow::Result<()> {
    let _turn = share_driver();
    let Some(name) = graphics_cards().pop() else { return Ok(()) };

    let named = Gpu::open(None, &name.to_uppercase()[1..])?;
    let missing = Gpu::open(None, "a card nobody has")?;

    assert_eq!(named.adapter.get_info().name, name);
    assert_eq!(missing.adapter.get_info().name, Gpu::new()?.adapter.get_info().name);
    Ok(())
}

#[test]
fn a_picture_comes_back_whole_from_the_gpu() -> anyhow::Result<()> {
    let Some(gpu) = open_gpu() else { return Ok(()) };
    // A width whose rows are padded on their way back.
    let picture = pattern(33, 5);

    let back = Download::start(&gpu, &upload(&gpu, &picture))?.wait(&gpu.device)?;

    let expected: Vec<u8> = picture.pixels.iter().flat_map(|[red, green, blue, _]| [*red, *green, *blue]).collect();
    assert_eq!(back, expected);
    Ok(())
}
