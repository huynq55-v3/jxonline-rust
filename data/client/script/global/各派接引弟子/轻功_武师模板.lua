-- Võ Sư dạy Khinh Công (template dùng chung cho cả 5 Tân Thủ Thôn, UTF-8)

function learn()
	local UTask_world05 = GetTask(33)

	if UTask_world05 == 0 then
		Say("Võ Sư: Quyền ngạn có câu: “Ngoài luyện gân cốt da thịt, trong luyện một hơi chân khí”, lại có thuyết “Ngoài rèn gân xương bì mao, trong dưỡng ý chí tinh khí thần”. Tóm lại, tập võ phải nội ngoại kiêm tu. Thiếu hiệp, ta thấy ngươi tư chất không tồi, chi bằng theo ta luyện vài chiêu, học phí nhập môn chỉ cần 50 lượng bạc.", 2, "Học/yes", "Không học/no")
		return
	end

	if UTask_world05 == 2 then
		local Task0028 = GetTaskTemp(28)
		if Task0028 >= 50 then
			Say("Võ Sư: Ngoại công càng thâm hậu thì sức chịu đòn càng bền, tu luyện ngoại công là căn bản để lập thân trên giang hồ. Tiếp theo ngươi hãy đi đánh 50 lần Bao Cát, chú ý thời cơ ra chiêu.", 0)
			SetTask(33, 4)
		else
			Say("Võ Sư: Tu hành của ngươi vẫn chưa đủ, hãy kiên nhẫn tiếp tục đánh Mộc Cọc đi.", 0)
		end
		return
	end

	if UTask_world05 == 4 then
		local Task0029 = GetTaskTemp(29)
		if Task0029 >= 50 then
			Say("Võ Sư: Luyện quyền không luyện công, đến già thành công cốc. Đợi ngươi có đủ nội công thâm hậu thì mới học được võ công cao thâm. Bây giờ ngươi có thể đi đánh 50 lần Mộc Nhân rồi.", 0)
			SetTask(33, 6)
		else
			Say("Võ Sư: Tu hành của ngươi vẫn chưa đủ, hãy kiên nhẫn tiếp tục đánh Bao Cát đi.", 0)
		end
		return
	end

	if UTask_world05 == 6 then
		local Task0030 = GetTaskTemp(30)
		if Task0030 >= 50 then
			Say("Võ Sư: Bây giờ ta truyền thụ Khinh Công cho ngươi, thi triển Khinh Công có thể nhanh chóng nhảy vọt qua chướng ngại và thoát khỏi chiến trường.", 0)
			AddMagic(210, 1)
			Msg2Player("Chúc mừng ngươi đã học thành Khinh Công!")
			SetTask(33, 10)
		else
			Say("Võ Sư: Tu hành của ngươi vẫn chưa đủ, hãy kiên nhẫn tiếp tục đánh Mộc Nhân đi.", 0)
		end
		return
	end

	if UTask_world05 == 10 then
		Say("Võ Sư: Ta chẳng còn gì để dạy ngươi nữa, hãy nhớ siêng năng khổ luyện, sau này ngươi có thể đến đây tập luyện bất cứ lúc nào.", 0)
		return
	end

	Say("Võ Sư: Hạ luyện tam phục, đông luyện tam cửu, đạo luyện võ một ngày cũng không thể lơi là!", 0)
end

function yes()
	if GetCash() >= 50 then
		Pay(50)
		Say("Võ Sư: Đạo tập võ phải bắt đầu từ căn bản, hãy qua bên kia đánh 50 lần Mộc Cọc trước đi.", 0)
		SetTask(33, 2)
	else
		Say("Võ Sư: Gom đủ 50 lượng bạc rồi hãy quay lại học nghệ nhé.", 0)
	end
end

function no()
	Say("Võ Sư: Không có danh sư chỉ điểm thì như kẻ mù mò cửa, tốn công vô ích, e rằng cả đời cũng khó lĩnh ngộ được chân cảnh võ học.", 0)
end
