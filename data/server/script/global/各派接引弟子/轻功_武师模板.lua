-- Võ Sư Tân Thủ Thôn: nhiệm vụ Sơ nhập (Long Ngũ), bán Thịt tươi và dạy Khinh Công (UTF-8)

Include("\\script\\task\\newtask\\education\\jiaoyutasknpc.lua")
Include("\\script\\task\\newtask\\branch\\branch_head.lua")

function learn()
	local Uworld1000 = nt_getTask(1000)
	local Uworld1067 = nt_getTask(1067)
	if (Uworld1067 < 10) and (Uworld1000 > 200) then
		Say(
			"Võ Sư: Dạo này không hiểu sao lại có nhiều người đến tìm ta thế! Đừng nói là ngươi cũng tìm ta nhé!",
			5,
			"Ta đang làm nhiệm vụ Sơ nhập, đến tìm người xin giúp đỡ!/education_wushi",
			"Ta muốn làm nhiệm vụ bán thịt tươi/education_collectmeat",
			"Ta muốn học Khinh công/education_fly",
			"Ta muốn chuyển đổi kỹ năng Ngũ hành/education_changewuxing",
			"Không có gì! Chỉ là đi ngang qua thôi!/no"
		)
	else
		Say(
			"Võ Sư: Dạo này không hiểu sao lại có nhiều người đến tìm ta thế! Đừng nói là ngươi cũng tìm ta nhé!",
			4,
			"Ta đang làm nhiệm vụ Sơ nhập, đến tìm người xin giúp đỡ!/education_wushi",
			"Ta muốn làm nhiệm vụ bán thịt tươi/education_collectmeat",
			"Ta muốn học Khinh công/education_fly",
			"Không có gì! Chỉ là đi ngang qua thôi!/no"
		)
	end
end

function education_fly()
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

function education_collectmeat()
	local Uworld1065 = nt_getTask(1065)
	Describe(
		DescLink_WuShi.."<#>: Ngươi hiện đang có "..Uworld1065.." miếng thịt tươi. Ta muốn ngươi ra ngoài rừng tìm thêm một ít nữa. Mang về đây ta sẽ tặng ngươi một số điểm kinh nghiệm, có đồng ý không? Có thể ấn phím <color=red>F12<color> để xem hướng dẫn chi tiết về nhiệm vụ!",
		3,
		"Đương nhiên! Dù sao ta cũng muốn tìm chút ít kinh nghiệm/education_givemeat",
		"Ta đến để giao thịt/education_havemeat",
		"Để ta suy nghĩ lại!/no"
	)
end

function education_givemeat()
	local Uworld1066 = nt_getTask(1066)
	if (Uworld1066 > 0) then
		Describe(
			DescLink_WuShi.."<#>: Ngươi đã nhận nhiệm vụ tìm thịt tươi rồi! Không cần nhận nữa! Hãy tìm thêm "..Uworld1066.." miếng thịt tươi đi! Có thể ấn phím <color=red>F12<color> để xem hướng dẫn chi tiết về nhiệm vụ!",
			1,
			"Kết thúc đối thoại/no"
		)
	else
		Uworld1066 = random(5, 20)
		nt_setTask(1066, Uworld1066)
		Describe(
			DescLink_WuShi.."<#>: Hiện giờ ta cần "..Uworld1066.." miếng thịt tươi, hãy đi tìm giúp ta!",
			1,
			"Kết thúc đối thoại/no"
		)
	end
end

function education_havemeat()
	local Uworld1068 = nt_getTask(1068)
	local Uworld1069 = nt_getTask(1069)
	local Uworld1065 = nt_getTask(1065)
	local Uworld1066 = nt_getTask(1066)
	if (Uworld1066 ~= 0) then
		if (Uworld1065 >= Uworld1066) then
			if (GetGameTime() >= Uworld1068) and (Uworld1069 >= 0) and (Uworld1069 < 3) and (Uworld1066 >= 5) then
				AddRepute(1)
				Msg2Player("Bạn nhận được 1 điểm danh vọng.")
				Uworld1069 = Uworld1069 + 1
				if (Uworld1069 == 3) then
					nt_setTask(1069, 0)
					Uworld1068 = GetGameTime() + 43200
					nt_setTask(1068, Uworld1068)
				else
					nt_setTask(1069, Uworld1069)
					Uworld1068 = GetGameTime()
					nt_setTask(1068, Uworld1068)
				end
			end
			AddOwnExp(Uworld1066 * 10)
			Uworld1065 = Uworld1065 - Uworld1066
			nt_setTask(1065, Uworld1065)
			nt_setTask(1066, 0)
			Talk(1, "", "Thật xuất sắc! Hãy nhận lấy tiền và điểm kinh nghiệm!")
		else
			Describe(
				DescLink_WuShi.."<#>: Hiện giờ ta cần "..Uworld1066.." miếng thịt tươi. Ngươi hiện đang có "..Uworld1065.." miếng, cố gắng tìm thêm đi!",
				1,
				"Kết thúc đối thoại/no"
			)
		end
	else
		Talk(1, "", "Võ Sư: Chưa làm xong nhiệm vụ mà dám đến gạt ta à? Người đâu, tiễn khách!")
	end
end

function education_changewuxing()
	local Uworld1067 = nt_getTask(1067)
	if Uworld1067 >= 10 then
		Talk(1, "", "Võ Sư: Ngươi đã hoàn thành chuyển đổi kỹ năng Ngũ hành rồi.")
		return
	end
	if (HaveMagic(445) ~= -1) then DelMagic(445) end
	if (HaveMagic(446) ~= -1) then DelMagic(446) end
	if (HaveMagic(447) ~= -1) then DelMagic(447) end
	if (HaveMagic(448) ~= -1) then DelMagic(448) end
	if (HaveMagic(449) ~= -1) then DelMagic(449) end
	nt_setTask(1067, 10)
	Talk(1, "", "Võ Sư: Đã hoàn tất chuyển đổi kỹ năng Ngũ hành sơ nhập cho ngươi.")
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
