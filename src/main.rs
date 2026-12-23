fn main(){
  let _ = openh264::encoder::Encoder::new();
  let _ = fdk_aac::enc::Encoder::new(fdk_aac::enc::EncoderParams{bit_rate:fdk_aac::enc::BitRate::Cbr(192000),sample_rate:44100,transport:fdk_aac::enc::Transport::Raw,channels:fdk_aac::enc::ChannelMode::Stereo,audio_object_type:fdk_aac::enc::AudioObjectType::Mpeg4LowComplexity});
  println!("ok");
}
